//! Selling: pricing an order, taking payment, and moving its stock. Every
//! transition locks the order and runs in one transaction with its stock
//! movements.
//!
//! Go behavior kept for the web app: a refund never changes the order's
//! `payment_status`, and an update doesn't re-apply a promotion.

use chrono::{Local, Utc};
use nexpos_db::{
    CompanyId,
    company_settings::{self, CompanySettings},
    customers,
    orders::{self as db, AppliedPromotion, Order, Payment},
    products::{self, SaleVariant},
    promotions::{self, Promotion},
    stock::{self, NewMovement},
};
use nexpos_domain::{
    pricing::{self, PriceRules, PromoTerms},
    status::{
        FulfillmentStatus, FulfillmentType, MovementKind, OrderStatus, PaymentState, PaymentStatus,
    },
};
use rust_decimal::Decimal;
use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::{
    Actor, Caller,
    shifts::{Till, drawer},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Order not found")]
    NotFound,
    #[error("Customer not found")]
    CustomerNotFound,
    #[error("Product variant not found")]
    VariantNotFound,
    #[error("Payment not found")]
    PaymentNotFound,
    #[error("Customer is required for delivery orders")]
    CustomerRequired,
    #[error("Stok {sku} tidak cukup (tersedia: {available}, diminta: {requested})")]
    OutOfStock {
        sku: String,
        available: i64,
        requested: i64,
    },
    /// Holds what only a draft can be: "updated" or "confirmed".
    #[error("Only draft orders can be {0}")]
    NotDraft(&'static str),
    #[error("Cannot add payment to this order")]
    NotPayable,
    #[error("Payment is more than the amount due")]
    Overpaid,
    #[error("Only confirmed orders can be completed")]
    NotConfirmed,
    #[error("Order must be fully paid before completion")]
    NotPaid,
    #[error("Cannot cancel this order")]
    NotCancellable,
    #[error("Cannot cancel a fully paid order. Use void with refund instead.")]
    AlreadyPaid,
    #[error("Cannot void this order")]
    NotVoidable,
    #[error("Payment does not belong to this order")]
    PaymentOfAnotherOrder,
    #[error("Refund amount exceeds available amount")]
    RefundTooLarge,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub variant_id: i64,
    pub quantity: i64,
    pub discount: Decimal,
}

#[derive(Debug, Clone, Copy)]
pub struct NewPayment<'a> {
    pub method: &'a str,
    pub amount: Decimal,
    pub reference_no: Option<&'a str>,
}

pub struct NewOrder<'a> {
    pub customer_id: Option<i64>,
    pub fulfillment_type: FulfillmentType,
    pub shipping_address: Option<&'a str>,
    pub items: &'a [Item],
    pub payments: &'a [NewPayment<'a>],
    pub notes: Option<&'a str>,
    /// Canonical UUID text.
    pub offline_id: Option<&'a str>,
    pub promo_code: Option<&'a str>,
}

/// What an update changes; `None` leaves a field as it is, and so do no items.
#[derive(Default)]
pub struct OrderChanges<'a> {
    pub customer_id: Option<i64>,
    pub fulfillment_type: Option<FulfillmentType>,
    pub shipping_address: Option<String>,
    pub items: &'a [Item],
    pub notes: Option<String>,
}

pub struct Preview {
    pub subtotal: Decimal,
    pub item_discount: Decimal,
    pub promo_discount: Decimal,
    pub tax: Decimal,
    pub grand_total: Decimal,
    pub promotion: Option<Promotion>,
}

pub struct Refund<'a> {
    pub payment_id: i64,
    pub amount: Decimal,
    pub reason: &'a str,
}

// ============== Pricing ==============

async fn settings_of(db: impl PgExecutor<'_>, company_id: CompanyId) -> Result<CompanySettings> {
    Ok(company_settings::get(db, company_id)
        .await?
        .unwrap_or_else(|| CompanySettings::defaults(company_id)))
}

fn price_rules(s: &CompanySettings) -> PriceRules {
    PriceRules {
        tax_enabled: s.tax_enabled,
        tax_rate: s.tax_rate,
        tax_inclusive: s.tax_inclusive,
        rounding_enabled: s.rounding_enabled,
        rounding_amount: s.rounding_amount,
    }
}

/// A line ready to insert.
struct PricedLine {
    variant: SaleVariant,
    quantity: i64,
    unit_price: Decimal,
    discount: Decimal,
    subtotal: Decimal,
    gross: Decimal,
    tax: Decimal,
}

async fn price_line(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    item: &Item,
    rules: &PriceRules,
) -> Result<PricedLine> {
    let variant = products::variant_for_company(db, company_id, item.variant_id)
        .await?
        .ok_or(Error::VariantNotFound)?;
    let unit_price = pricing::effective_price(
        variant.price,
        variant.sale_price,
        variant.sale_start,
        variant.sale_end,
        Utc::now(),
    );
    let amounts = pricing::line_amounts(unit_price, item.quantity, item.discount, rules);
    Ok(PricedLine {
        variant,
        quantity: item.quantity,
        unit_price,
        discount: item.discount,
        subtotal: amounts.subtotal,
        gross: amounts.gross,
        tax: amounts.tax,
    })
}

/// The sums of an order's lines.
#[derive(Default)]
struct Totals {
    gross: Decimal,
    discount: Decimal,
    tax: Decimal,
}

impl Totals {
    fn add(&mut self, line: &PricedLine) {
        self.gross += line.gross;
        self.discount += line.discount;
        self.tax += line.tax;
    }

    fn grand_total(&self, rules: &PriceRules) -> Decimal {
        pricing::grand_total(self.gross, self.discount, self.tax, rules)
    }
}

/// The best promotion for this subtotal: the named one, or the best active one.
/// A failed lookup means no promotion, as in Go.
async fn best_promotion(
    db: &PgPool,
    company_id: CompanyId,
    code: Option<&str>,
    subtotal: Decimal,
) -> (Option<Promotion>, Decimal) {
    let now = Utc::now();
    let candidates = match code.filter(|c| !c.is_empty()) {
        Some(code) => promotions::by_code(db, company_id, code)
            .await
            .ok()
            .flatten()
            .filter(|p| p.is_active && p.start_at <= now && p.end_at.is_none_or(|end| end >= now))
            .into_iter()
            .collect(),
        None => promotions::active(db, company_id, now)
            .await
            .unwrap_or_default(),
    };

    let mut best = None;
    let mut best_discount = Decimal::ZERO;
    for promo in candidates {
        let terms = PromoTerms {
            discount_type: promo.discount_type.as_deref(),
            discount_value: promo.discount_value,
            min_purchase: promo.min_purchase,
            max_discount: promo.max_discount,
        };
        if let Some(discount) = pricing::promotion_discount(&terms, subtotal)
            && discount > best_discount
        {
            best_discount = discount;
            best = Some(promo);
        }
    }
    (best, best_discount)
}

/// What an order would cost; nothing is written.
pub async fn preview(
    db: &PgPool,
    company_id: CompanyId,
    items: &[Item],
    promo_code: Option<&str>,
) -> Result<Preview> {
    let rules = price_rules(&settings_of(db, company_id).await?);
    let mut totals = Totals::default();
    for item in items {
        totals.add(&price_line(db, company_id, item, &rules).await?);
    }

    let item_discount = totals.discount;
    let subtotal = totals.gross - item_discount;
    let (promotion, promo_discount) = best_promotion(db, company_id, promo_code, subtotal).await;
    totals.discount += promo_discount;
    Ok(Preview {
        subtotal,
        item_discount,
        promo_discount,
        tax: totals.tax,
        grand_total: totals.grand_total(&rules),
        promotion,
    })
}

// ============== Steps ==============

async fn insert_line(
    db: impl PgExecutor<'_>,
    order_id: i64,
    line: &PricedLine,
) -> sqlx::Result<()> {
    let v = &line.variant;
    db::create_item(
        db,
        &db::NewItem {
            order_id,
            product_id: v.product_id,
            product_variant_id: v.id,
            sku: &v.sku,
            product_name: &v.product_name,
            variant_name: &v.name,
            variant_attributes: v.attributes.as_ref(),
            unit_price: line.unit_price,
            unit_cost: v.standard_cost,
            quantity: line.quantity,
            discount_amount: line.discount,
            tax_amount: line.tax,
            subtotal: line.subtotal,
            cogs_amount: v.standard_cost * Decimal::from(line.quantity),
        },
    )
    .await
}

async fn check_customer(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    customer_id: i64,
) -> Result<()> {
    customers::get(db, company_id, customer_id)
        .await?
        .map(|_| ())
        .ok_or(Error::CustomerNotFound)
}

async fn lock(conn: &mut PgConnection, company_id: CompanyId, id: i64) -> Result<Order> {
    db::lock(conn, company_id, id).await?.ok_or(Error::NotFound)
}

/// Which way an order's stock goes.
#[derive(Clone, Copy)]
enum StockMove {
    Sold,
    Returned,
}

/// Moves stock for every tracked line, locking in variant order so two orders
/// sharing variants cannot deadlock. A sale below zero floors at zero and leaves a
/// trail for the next stock opname.
async fn move_stock(
    conn: &mut PgConnection,
    order: &Order,
    direction: StockMove,
) -> sqlx::Result<()> {
    let mut items = db::items_of(&mut *conn, order.id).await?;
    items.sort_by_key(|item| item.product_variant_id.unwrap_or(0));

    for item in items {
        let Some(variant_id) = item.product_variant_id else {
            continue;
        };
        let current = stock::lock(conn, variant_id, order.branch_id).await?;
        let before = i64::from(current.quantity);
        let quantity = i64::from(item.quantity);
        let (kind, reference_type, mut after) = match direction {
            StockMove::Sold => (MovementKind::Out, "order", before - quantity),
            StockMove::Returned => (MovementKind::In, "order_void", before + quantity),
        };
        if after < 0 {
            tracing::warn!(
                variant_id,
                branch_id = order.branch_id,
                order_id = order.id,
                stock = before,
                sold = quantity,
                "stock below zero on sale, clamping to 0"
            );
            after = 0;
        }
        stock::record_movement(
            &mut *conn,
            &NewMovement {
                variant_id,
                branch_id: order.branch_id,
                kind,
                quantity,
                stock_before: before,
                stock_after: after,
                unit_cost: None,
                reference_type: Some(reference_type),
                reference_id: Some(order.id),
                note: None,
                created_by: None,
            },
        )
        .await?;
        stock::set_quantity(&mut *conn, variant_id, order.branch_id, after).await?;
    }
    Ok(())
}

/// The branch an order was made at is where its money changes hands.
fn till_of(by: Caller, order: &Order) -> Till {
    Till {
        company_id: by.company_id,
        branch_id: order.branch_id,
        user_id: by.user_id,
    }
}

/// Gives back `amount` of a locked payment, out of the drawer it belongs to.
async fn give_back(
    conn: &mut PgConnection,
    till: Till,
    mut payment: Payment,
    amount: Decimal,
    reason: &str,
) -> Result<()> {
    payment.refund_shift_id = drawer(conn, till, payment.shift_id).await?;
    payment.refunded_amount += amount;
    payment.refunded_at = Some(Utc::now());
    payment.refund_reason = Some(reason.to_owned());
    payment.status = if payment.refunded_amount >= payment.amount {
        PaymentState::Refunded
    } else {
        PaymentState::PartiallyRefunded
    };
    db::update_payment(&mut *conn, &payment).await?;
    Ok(())
}

/// The only payment that can be given change from.
const CASH: &str = "cash";

/// Records payments less their change, then completes a fully paid counter order when the company
/// wants that, deducting its stock in the same transaction.
async fn take_payments(
    conn: &mut PgConnection,
    order: &mut Order,
    payments: &[NewPayment<'_>],
    settings: &CompanySettings,
    till: Till,
) -> Result<()> {
    let now = Utc::now();
    let shift_id = drawer(conn, till, None).await?;
    let due = order.grand_total - db::total_paid(&mut *conn, order.id).await?;
    let handed_over: Decimal = payments.iter().map(|p| p.amount).sum();
    let mut change = (handed_over - due).max(Decimal::ZERO);
    for p in payments {
        let given_back = if p.method == CASH {
            change.min(p.amount)
        } else {
            Decimal::ZERO
        };
        change -= given_back;
        db::create_payment(
            &mut *conn,
            &db::NewPayment {
                order_id: order.id,
                method: p.method,
                amount: p.amount - given_back,
                change_amount: given_back,
                reference_no: p.reference_no,
                paid_at: now,
                shift_id,
            },
        )
        .await?;
    }
    if change > Decimal::ZERO {
        return Err(Error::Overpaid);
    }
    let total_paid = db::total_paid(&mut *conn, order.id).await?;
    order.payment_status = pricing::payment_status(total_paid, order.grand_total);
    if order.payment_status == PaymentStatus::Paid {
        order.paid_at.get_or_insert(now);
    } else {
        order.paid_at = None;
    }

    let auto_complete = settings.auto_complete_counter_orders
        && order.fulfillment_type == FulfillmentType::Counter
        && order.payment_status == PaymentStatus::Paid
        && matches!(order.status, OrderStatus::Draft | OrderStatus::Confirmed);
    if auto_complete {
        if order.status == OrderStatus::Draft {
            order.confirmed_at = Some(now);
        }
        order.status = OrderStatus::Completed;
        order.completed_at = Some(now);
        order.paid_at = Some(now);
    }
    db::update(&mut *conn, order).await?;
    if auto_complete {
        move_stock(conn, order, StockMove::Sold).await?;
    }
    Ok(())
}

// ============== Use cases ==============

/// Prices and saves an order, with its payments if any. Returns its id.
pub async fn create(db: &PgPool, actor: Actor, new: &NewOrder<'_>) -> Result<i64> {
    let Actor {
        company_id,
        branch_id,
        user_id,
    } = actor;
    let settings = settings_of(db, company_id).await?;
    if let Some(customer) = new.customer_id {
        check_customer(db, company_id, customer).await?;
    }
    let delivery = new.fulfillment_type == FulfillmentType::Delivery;
    if delivery && settings.require_customer_for_delivery && new.customer_id.is_none() {
        return Err(Error::CustomerRequired);
    }

    let rules = price_rules(&settings);
    let mut totals = Totals::default();
    let mut lines = Vec::with_capacity(new.items.len());
    for item in new.items {
        let line = price_line(db, company_id, item, &rules).await?;
        let available = i64::from(stock::on_hand(db, line.variant.id, branch_id).await?);
        if available < item.quantity {
            return Err(Error::OutOfStock {
                sku: line.variant.sku,
                available,
                requested: item.quantity,
            });
        }
        totals.add(&line);
        lines.push(line);
    }

    let subtotal = totals.gross - totals.discount;
    let (promotion, promo_discount) =
        best_promotion(db, company_id, new.promo_code, subtotal).await;
    totals.discount += promo_discount;

    // The order, its items, payments, and any stock deduction commit together.
    let mut tx = db.begin().await?;
    let date = Local::now().format("%Y%m%d").to_string();
    let order_no = db::next_order_no(&mut tx, company_id, &date).await?;
    let id = db::create(
        &mut *tx,
        &db::NewOrder {
            company_id,
            branch_id,
            order_no: &order_no,
            customer_id: new.customer_id,
            cashier_id: user_id,
            total_amount: totals.gross,
            total_discount: totals.discount,
            total_tax: totals.tax,
            grand_total: totals.grand_total(&rules),
            applied_promotion: promotion.as_ref().map(|p| AppliedPromotion {
                id: p.id,
                code: &p.code,
                name: &p.name,
                discount_amount: promo_discount,
            }),
            notes: new.notes,
            fulfillment_type: new.fulfillment_type,
            fulfillment_status: delivery.then_some(FulfillmentStatus::Pending.as_str()),
            shipping_address: new.shipping_address,
            offline_id: new.offline_id,
        },
    )
    .await?;
    for line in &lines {
        insert_line(&mut *tx, id, line).await?;
    }
    if !new.payments.is_empty() {
        let mut order = lock(&mut tx, company_id, id).await?;
        let till = Till {
            company_id,
            branch_id,
            user_id,
        };
        take_payments(&mut tx, &mut order, new.payments, &settings, till).await?;
    }
    tx.commit().await?;
    Ok(id)
}

/// Changes a draft. Its items and totals are replaced in one transaction, so a
/// failure midway cannot leave the draft without its items.
pub async fn update(
    db: &PgPool,
    company_id: CompanyId,
    id: i64,
    changes: OrderChanges<'_>,
) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut order = lock(&mut tx, company_id, id).await?;
    if order.status != OrderStatus::Draft {
        return Err(Error::NotDraft("updated"));
    }
    if let Some(customer) = changes.customer_id {
        check_customer(&mut *tx, company_id, customer).await?;
        order.customer_id = Some(customer);
    }
    if let Some(kind) = changes.fulfillment_type {
        order.fulfillment_type = kind;
    }
    if changes.shipping_address.is_some() {
        order.shipping_address = changes.shipping_address;
    }
    if changes.notes.is_some() {
        order.notes = changes.notes;
    }

    if !changes.items.is_empty() {
        db::delete_items(&mut *tx, order.id).await?;
        let rules = price_rules(&settings_of(&mut *tx, company_id).await?);
        let mut totals = Totals::default();
        for item in changes.items {
            let line = price_line(&mut *tx, company_id, item, &rules).await?;
            insert_line(&mut *tx, order.id, &line).await?;
            totals.add(&line);
        }
        order.total_amount = totals.gross;
        order.total_discount = totals.discount;
        order.total_tax = totals.tax;
        order.grand_total = totals.grand_total(&rules);
    }
    db::update(&mut *tx, &order).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn confirm(db: &PgPool, company_id: CompanyId, id: i64) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut order = lock(&mut tx, company_id, id).await?;
    if order.status != OrderStatus::Draft {
        return Err(Error::NotDraft("confirmed"));
    }
    order.status = OrderStatus::Confirmed;
    order.confirmed_at = Some(Utc::now());
    db::update(&mut *tx, &order).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn add_payments(
    db: &PgPool,
    by: Caller,
    id: i64,
    payments: &[NewPayment<'_>],
) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut order = lock(&mut tx, by.company_id, id).await?;
    if !matches!(order.status, OrderStatus::Draft | OrderStatus::Confirmed) {
        return Err(Error::NotPayable);
    }
    let settings = settings_of(&mut *tx, by.company_id).await?;
    let till = till_of(by, &order);
    take_payments(&mut tx, &mut order, payments, &settings, till).await?;
    tx.commit().await?;
    Ok(())
}

/// Finishes a paid order and takes its items out of stock. The fulfillment status
/// is only saved for a delivery.
pub async fn complete(
    db: &PgPool,
    company_id: CompanyId,
    id: i64,
    fulfillment_status: Option<FulfillmentStatus>,
) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut order = lock(&mut tx, company_id, id).await?;
    if order.status != OrderStatus::Confirmed {
        return Err(Error::NotConfirmed);
    }
    if order.payment_status != PaymentStatus::Paid {
        return Err(Error::NotPaid);
    }
    if let Some(status) = fulfillment_status
        && order.fulfillment_type == FulfillmentType::Delivery
    {
        order.fulfillment_status = Some(status.as_str().to_owned());
    }
    order.status = OrderStatus::Completed;
    order.completed_at = Some(Utc::now());
    db::update(&mut *tx, &order).await?;
    // Stock moves in the same transaction: either both happen or neither.
    move_stock(&mut tx, &order, StockMove::Sold).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn cancel(db: &PgPool, company_id: CompanyId, id: i64, reason: &str) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut order = lock(&mut tx, company_id, id).await?;
    if !matches!(order.status, OrderStatus::Draft | OrderStatus::Confirmed) {
        return Err(Error::NotCancellable);
    }
    if order.payment_status == PaymentStatus::Paid {
        return Err(Error::AlreadyPaid);
    }
    order.status = OrderStatus::Cancelled;
    order.cancelled_at = Some(Utc::now());
    order.cancel_reason = Some(reason.to_owned());
    db::update(&mut *tx, &order).await?;
    tx.commit().await?;
    Ok(())
}

/// Undoes a sale, putting its stock back if it had been taken.
pub async fn void(db: &PgPool, by: Caller, id: i64, reason: &str) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut order = lock(&mut tx, by.company_id, id).await?;
    let was_completed = match order.status {
        OrderStatus::Completed => true,
        OrderStatus::Confirmed => false,
        OrderStatus::Draft | OrderStatus::Cancelled | OrderStatus::Voided => {
            return Err(Error::NotVoidable);
        }
    };
    order.status = OrderStatus::Voided;
    order.voided_at = Some(Utc::now());
    order.void_reason = Some(reason.to_owned());
    if matches!(
        order.payment_status,
        PaymentStatus::Paid | PaymentStatus::Partial
    ) {
        order.payment_status = PaymentStatus::Refunded;
    }
    db::update(&mut *tx, &order).await?;
    for payment in db::lock_refundable(&mut *tx, order.id).await? {
        let left = payment.amount - payment.refunded_amount;
        give_back(&mut tx, till_of(by, &order), payment, left, reason).await?;
    }
    if was_completed {
        move_stock(&mut tx, &order, StockMove::Returned).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Gives back part or all of one payment.
pub async fn refund(db: &PgPool, by: Caller, id: i64, refund: &Refund<'_>) -> Result<()> {
    let mut tx = db.begin().await?;
    let order = db::get(&mut *tx, by.company_id, id)
        .await?
        .ok_or(Error::NotFound)?;
    let payment = db::lock_payment(&mut *tx, refund.payment_id)
        .await?
        .ok_or(Error::PaymentNotFound)?;
    if payment.order_id != id {
        return Err(Error::PaymentOfAnotherOrder);
    }
    if refund.amount > payment.amount - payment.refunded_amount {
        return Err(Error::RefundTooLarge);
    }
    give_back(
        &mut tx,
        till_of(by, &order),
        payment,
        refund.amount,
        refund.reason,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
