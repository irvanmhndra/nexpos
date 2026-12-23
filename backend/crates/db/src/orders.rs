//! `orders`, `order_items`, and `payments`, like the Go repositories. Items,
//! payments, and names load in one query per page rather than one per order.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use nexpos_domain::status::{FulfillmentType, OrderStatus, PaymentState, PaymentStatus};
use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool, Postgres, QueryBuilder, types::Json};

use crate::CompanyId;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Order {
    pub id: i64,
    pub company_id: CompanyId,
    pub branch_id: i64,
    pub order_no: String,
    pub customer_id: Option<i64>,
    pub cashier_id: i64,
    #[sqlx(try_from = "String")]
    pub status: OrderStatus,
    pub total_amount: Decimal,
    pub total_discount: Decimal,
    pub total_tax: Decimal,
    pub grand_total: Decimal,
    pub applied_promotions: Option<Json<Value>>,
    pub notes: Option<String>,
    #[sqlx(try_from = "String")]
    pub payment_status: PaymentStatus,
    #[sqlx(try_from = "String")]
    pub fulfillment_type: FulfillmentType,
    pub fulfillment_status: Option<String>,
    pub shipping_address: Option<String>,
    pub confirmed_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub voided_at: Option<DateTime<Utc>>,
    pub cancel_reason: Option<String>,
    pub void_reason: Option<String>,
    pub offline_id: Option<String>,
    pub synced_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OrderItem {
    pub id: i64,
    pub order_id: i64,
    pub product_id: Option<i64>,
    pub product_variant_id: Option<i64>,
    pub sku: String,
    pub product_name: String,
    pub variant_name: Option<String>,
    pub variant_attributes: Option<Json<Value>>,
    pub unit_price: Decimal,
    pub unit_cost: Decimal,
    pub quantity: i32,
    pub discount_amount: Decimal,
    pub tax_amount: Decimal,
    pub subtotal: Decimal,
    pub cogs_amount: Decimal,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Payment {
    pub id: i64,
    pub order_id: i64,
    pub method: String,
    /// What the shop kept: the cash handed over less `change_amount`.
    pub amount: Decimal,
    pub change_amount: Decimal,
    pub reference_no: Option<String>,
    #[sqlx(try_from = "String")]
    pub status: PaymentState,
    pub refunded_amount: Decimal,
    pub refunded_at: Option<DateTime<Utc>>,
    pub refund_reason: Option<String>,
    pub paid_at: DateTime<Utc>,
    /// The shifts whose drawers it went into and was given back from.
    pub shift_id: Option<i64>,
    pub refund_shift_id: Option<i64>,
}

/// The promotion an order got, kept as it was at the time.
pub struct AppliedPromotion<'a> {
    pub id: i64,
    pub code: &'a str,
    pub name: &'a str,
    pub discount_amount: Decimal,
}

pub struct NewOrder<'a> {
    pub company_id: CompanyId,
    pub branch_id: i64,
    pub order_no: &'a str,
    pub customer_id: Option<i64>,
    pub cashier_id: i64,
    pub total_amount: Decimal,
    pub total_discount: Decimal,
    pub total_tax: Decimal,
    pub grand_total: Decimal,
    pub applied_promotion: Option<AppliedPromotion<'a>>,
    pub notes: Option<&'a str>,
    pub fulfillment_type: FulfillmentType,
    pub fulfillment_status: Option<&'a str>,
    pub shipping_address: Option<&'a str>,
    /// Canonical UUID text.
    pub offline_id: Option<&'a str>,
}

pub struct NewItem<'a> {
    pub order_id: i64,
    pub product_id: i64,
    pub product_variant_id: i64,
    pub sku: &'a str,
    pub product_name: &'a str,
    pub variant_name: &'a str,
    pub variant_attributes: Option<&'a Json<Value>>,
    pub unit_price: Decimal,
    pub unit_cost: Decimal,
    pub quantity: i64,
    pub discount_amount: Decimal,
    pub tax_amount: Decimal,
    pub subtotal: Decimal,
    pub cogs_amount: Decimal,
}

#[derive(Default)]
pub struct ListFilter<'a> {
    pub search: &'a str,
    pub status: Option<&'a str>,
    pub payment_status: Option<&'a str>,
    pub fulfillment_type: Option<&'a str>,
    pub fulfillment_status: Option<&'a str>,
    pub customer_id: Option<i64>,
    pub date_from: Option<&'a str>,
    pub date_to: Option<&'a str>,
    /// Only orders of these branches; `None` for all.
    pub branches: Option<&'a [i64]>,
    pub limit: i64,
    pub offset: i64,
}

const COLUMNS: &str = "id, company_id, branch_id, order_no, customer_id, cashier_id, status, \
     total_amount, total_discount, total_tax, grand_total, applied_promotions, notes, \
     payment_status, fulfillment_type, fulfillment_status, shipping_address, \
     confirmed_at, paid_at, completed_at, cancelled_at, voided_at, \
     cancel_reason, void_reason, offline_id::text AS offline_id, synced_at, created_at, updated_at";

const ITEM_COLUMNS: &str = "id, order_id, product_id, product_variant_id, sku, product_name, variant_name, \
     variant_attributes, unit_price, unit_cost, quantity, discount_amount, tax_amount, subtotal, cogs_amount";

const PAYMENT_COLUMNS: &str = "id, order_id, method, amount, change_amount, reference_no, status, refunded_amount, \
     refunded_at, refund_reason, paid_at, shift_id, refund_shift_id";

pub async fn get(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    id: i64,
) -> sqlx::Result<Option<Order>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM orders WHERE id = $1 AND company_id = $2"
    )))
    .bind(id)
    .bind(company_id)
    .fetch_optional(db)
    .await
}

pub async fn branch_of(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    id: i64,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar!(
        "SELECT branch_id FROM orders WHERE id = $1 AND company_id = $2",
        id,
        company_id.0
    )
    .fetch_optional(db)
    .await
}

/// Locks the row until the transaction ends, so concurrent state changes on an
/// order run one after another.
pub async fn lock(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    id: i64,
) -> sqlx::Result<Option<Order>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM orders WHERE id = $1 AND company_id = $2 FOR UPDATE"
    )))
    .bind(id)
    .bind(company_id)
    .fetch_optional(db)
    .await
}

/// Same filters, order (newest first), and count as the Go repository. Dates are
/// bound as text and cast, so an unparseable one is an error from Postgres.
pub async fn list(
    db: &PgPool,
    company_id: CompanyId,
    f: &ListFilter<'_>,
) -> sqlx::Result<(Vec<Order>, i64)> {
    let filter = |q: &mut QueryBuilder<Postgres>| {
        q.push(" WHERE company_id = ").push_bind(company_id);
        if let Some(branches) = f.branches {
            q.push(" AND branch_id = ANY(")
                .push_bind(branches.to_vec())
                .push(")");
        }
        if !f.search.is_empty() {
            q.push(" AND order_no ILIKE ")
                .push_bind(format!("%{}%", f.search));
        }
        for (column, value) in [
            ("status", f.status),
            ("payment_status", f.payment_status),
            ("fulfillment_type", f.fulfillment_type),
            ("fulfillment_status", f.fulfillment_status),
        ] {
            if let Some(value) = value {
                q.push(format!(" AND {column} = "))
                    .push_bind(value.to_owned());
            }
        }
        if let Some(customer) = f.customer_id {
            q.push(" AND customer_id = ").push_bind(customer);
        }
        if let Some(from) = f.date_from {
            q.push(" AND created_at >= ")
                .push_bind(from.to_owned())
                .push("::timestamptz");
        }
        if let Some(to) = f.date_to {
            q.push(" AND created_at <= ")
                .push_bind(to.to_owned())
                .push("::date + interval '1 day'");
        }
    };
    let mut count = QueryBuilder::new("SELECT COUNT(*) FROM orders");
    filter(&mut count);
    let total: i64 = count.build_query_scalar().fetch_one(db).await?;

    let mut rows = QueryBuilder::new(format!("SELECT {COLUMNS} FROM orders"));
    filter(&mut rows);
    rows.push(" ORDER BY created_at DESC LIMIT ")
        .push_bind(f.limit)
        .push(" OFFSET ")
        .push_bind(f.offset);
    Ok((rows.build_query_as().fetch_all(db).await?, total))
}

pub async fn create(db: impl PgExecutor<'_>, o: &NewOrder<'_>) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        "INSERT INTO orders (company_id, branch_id, order_no, customer_id, cashier_id, status, \
             total_amount, total_discount, total_tax, grand_total, applied_promotions, notes, \
             payment_status, fulfillment_type, fulfillment_status, shipping_address, offline_id) \
         VALUES ($1, $2, $3, $4, $5, 'draft', $6, $7, $8, $9, \
             CASE WHEN $10::bigint IS NOT NULL THEN jsonb_build_object( \
                 'id', $10::bigint, 'code', $16::text, 'name', $17::text, \
                 'discount_amount', trim_scale($18::numeric)) END, \
             $11, 'unpaid', $12, $13, $14, $15::text::uuid) \
         RETURNING id",
        o.company_id.0,
        o.branch_id,
        o.order_no,
        o.customer_id,
        o.cashier_id,
        o.total_amount,
        o.total_discount,
        o.total_tax,
        o.grand_total,
        o.applied_promotion.as_ref().map(|p| p.id),
        o.notes,
        o.fulfillment_type.as_str(),
        o.fulfillment_status,
        o.shipping_address,
        o.offline_id,
        o.applied_promotion.as_ref().map(|p| p.code),
        o.applied_promotion.as_ref().map(|p| p.name),
        o.applied_promotion.as_ref().map(|p| p.discount_amount)
    )
    .fetch_one(db)
    .await
}

/// Saves everything a transition can change, like the Go `Update`.
pub async fn update(db: impl PgExecutor<'_>, o: &Order) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE orders SET customer_id = $1, status = $2, total_amount = $3, total_discount = $4, \
             total_tax = $5, grand_total = $6, notes = $7, payment_status = $8, fulfillment_type = $9, \
             fulfillment_status = $10, shipping_address = $11, confirmed_at = $12, paid_at = $13, \
             completed_at = $14, cancelled_at = $15, voided_at = $16, cancel_reason = $17, \
             void_reason = $18, synced_at = $19, updated_at = NOW() \
         WHERE id = $20 AND company_id = $21",
        o.customer_id,
        o.status.as_str(),
        o.total_amount,
        o.total_discount,
        o.total_tax,
        o.grand_total,
        o.notes.as_deref(),
        o.payment_status.as_str(),
        o.fulfillment_type.as_str(),
        o.fulfillment_status.as_deref(),
        o.shipping_address.as_deref(),
        o.confirmed_at,
        o.paid_at,
        o.completed_at,
        o.cancelled_at,
        o.voided_at,
        o.cancel_reason.as_deref(),
        o.void_reason.as_deref(),
        o.synced_at,
        o.id,
        o.company_id.0
    )
    .execute(db)
    .await?;
    Ok(())
}

/// `ORD-<prefix>-NNNN`: one past the company's highest number of the day. Until the
/// transaction ends, the company's other sales wait here for theirs.
pub async fn next_order_no(
    tx: &mut PgConnection,
    company_id: CompanyId,
    date_prefix: &str,
) -> sqlx::Result<String> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtext('orders.order_no'), hashint8($1))",
        company_id.0
    )
    .execute(&mut *tx)
    .await?;
    let next = sqlx::query_scalar!(
        "SELECT COALESCE(MAX(CAST(SUBSTRING(order_no FROM '[0-9]+$') AS INTEGER)), 0) + 1 AS \"next!\" \
         FROM orders WHERE company_id = $1 AND order_no LIKE $2",
        company_id.0,
        format!("ORD-{date_prefix}-%")
    )
    .fetch_one(tx)
    .await?;
    Ok(format!("ORD-{date_prefix}-{next:04}"))
}

pub async fn create_item(db: impl PgExecutor<'_>, i: &NewItem<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO order_items (order_id, product_id, product_variant_id, sku, product_name, \
             variant_name, variant_attributes, unit_price, unit_cost, quantity, discount_amount, \
             tax_amount, subtotal, cogs_amount) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::bigint, $11, $12, $13, $14)",
        i.order_id,
        i.product_id,
        i.product_variant_id,
        i.sku,
        i.product_name,
        i.variant_name,
        i.variant_attributes as _,
        i.unit_price,
        i.unit_cost,
        i.quantity,
        i.discount_amount,
        i.tax_amount,
        i.subtotal,
        i.cogs_amount
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete_items(db: impl PgExecutor<'_>, order_id: i64) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM order_items WHERE order_id = $1", order_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn items_of(db: impl PgExecutor<'_>, order_id: i64) -> sqlx::Result<Vec<OrderItem>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ITEM_COLUMNS} FROM order_items WHERE order_id = $1 ORDER BY id"
    )))
    .bind(order_id)
    .fetch_all(db)
    .await
}

/// Items of many orders, each list in id order.
pub async fn items_by_order(
    db: impl PgExecutor<'_>,
    order_ids: &[i64],
) -> sqlx::Result<HashMap<i64, Vec<OrderItem>>> {
    let rows: Vec<OrderItem> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ITEM_COLUMNS} FROM order_items WHERE order_id = ANY($1) ORDER BY id"
    )))
    .bind(order_ids)
    .fetch_all(db)
    .await?;
    let mut by_order: HashMap<i64, Vec<OrderItem>> = HashMap::new();
    for row in rows {
        by_order.entry(row.order_id).or_default().push(row);
    }
    Ok(by_order)
}

/// Payments of many orders, each list in id order.
pub async fn payments_by_order(
    db: impl PgExecutor<'_>,
    order_ids: &[i64],
) -> sqlx::Result<HashMap<i64, Vec<Payment>>> {
    let rows: Vec<Payment> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {PAYMENT_COLUMNS} FROM payments WHERE order_id = ANY($1) ORDER BY id"
    )))
    .bind(order_ids)
    .fetch_all(db)
    .await?;
    let mut by_order: HashMap<i64, Vec<Payment>> = HashMap::new();
    for row in rows {
        by_order.entry(row.order_id).or_default().push(row);
    }
    Ok(by_order)
}

pub async fn customer_names(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    ids: &[i64],
) -> sqlx::Result<HashMap<i64, String>> {
    let rows = sqlx::query!(
        "SELECT id, name FROM customers WHERE company_id = $1 AND id = ANY($2)",
        company_id.0,
        ids
    )
    .map(|r| (r.id, r.name))
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

pub async fn user_names(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    ids: &[i64],
) -> sqlx::Result<HashMap<i64, String>> {
    let rows = sqlx::query!(
        "SELECT id, name FROM users WHERE company_id = $1 AND id = ANY($2)",
        company_id.0,
        ids
    )
    .map(|r| (r.id, r.name))
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

pub struct NewPayment<'a> {
    pub order_id: i64,
    pub method: &'a str,
    pub amount: Decimal,
    pub change_amount: Decimal,
    pub reference_no: Option<&'a str>,
    pub paid_at: DateTime<Utc>,
    pub shift_id: Option<i64>,
}

pub async fn create_payment(db: impl PgExecutor<'_>, p: &NewPayment<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO payments (order_id, method, amount, change_amount, reference_no, status, paid_at, shift_id) \
         VALUES ($1, $2, $3, $4, $5, 'completed', $6, $7)",
        p.order_id,
        p.method,
        p.amount,
        p.change_amount,
        p.reference_no,
        p.paid_at,
        p.shift_id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The payments of an order with something left to give back, locked in id order.
pub async fn lock_refundable(db: impl PgExecutor<'_>, order_id: i64) -> sqlx::Result<Vec<Payment>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {PAYMENT_COLUMNS} FROM payments \
         WHERE order_id = $1 AND status != 'failed' AND refunded_amount < amount \
         ORDER BY id FOR UPDATE"
    )))
    .bind(order_id)
    .fetch_all(db)
    .await
}

/// Locks a payment: the refundable amount is checked and updated under the lock,
/// so concurrent refunds cannot exceed it.
pub async fn lock_payment(db: impl PgExecutor<'_>, id: i64) -> sqlx::Result<Option<Payment>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {PAYMENT_COLUMNS} FROM payments WHERE id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn update_payment(db: impl PgExecutor<'_>, p: &Payment) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE payments SET status = $1, refunded_amount = $2, refunded_at = $3, refund_reason = $4, refund_shift_id = $5 \
         WHERE id = $6",
        p.status.as_str(),
        p.refunded_amount,
        p.refunded_at,
        p.refund_reason.as_deref(),
        p.refund_shift_id,
        p.id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn total_paid(db: impl PgExecutor<'_>, order_id: i64) -> sqlx::Result<Decimal> {
    sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount - refunded_amount), 0) AS \"total!\" FROM payments \
         WHERE order_id = $1 AND status != 'failed'",
        order_id
    )
    .fetch_one(db)
    .await
}
