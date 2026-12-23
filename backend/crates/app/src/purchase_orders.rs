//! Buying: ordering from a supplier, and taking the goods into stock.
//!
//! Go behavior kept for the web app: creating answers with the costs as sent,
//! while reads show the columns (rounded to 2 places); receiving answers with the
//! `updated_at` from before the write.

use std::collections::HashMap;

use chrono::{Local, Utc};
use nexpos_db::{
    CompanyId, products,
    purchase_orders::{self as db, PurchaseOrder, PurchaseOrderItem},
    stock::{self, NewMovement},
    suppliers,
};
use nexpos_domain::status::{MovementKind, PurchaseOrderStatus};
use rust_decimal::Decimal;
use sqlx::{PgConnection, PgPool};

use crate::Actor;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Purchase order not found")]
    NotFound,
    #[error("Supplier not found")]
    SupplierNotFound,
    #[error("Product variant not found")]
    VariantNotFound,
    #[error("Purchase order cannot be received in its current status")]
    NotReceivable,
    #[error("Purchase order item not found")]
    UnknownItem,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy)]
pub struct Item<'a> {
    pub variant_id: Option<i64>,
    pub sku: &'a str,
    pub variant_name: &'a str,
    pub quantity: i64,
    pub unit_cost: Decimal,
}

pub struct NewPurchaseOrder<'a> {
    pub supplier_id: i64,
    pub notes: Option<&'a str>,
    pub items: &'a [Item<'a>],
}

#[derive(Debug, Clone, Copy)]
pub struct ReceivedItem {
    pub item_id: i64,
    pub quantity: i64,
}

pub struct WithItems {
    pub order: PurchaseOrder,
    pub items: Vec<PurchaseOrderItem>,
}

/// Orders from a supplier, for the actor's branch.
pub async fn create(db: &PgPool, actor: Actor, new: &NewPurchaseOrder<'_>) -> Result<WithItems> {
    let company_id = actor.company_id;
    if suppliers::get(db, company_id, new.supplier_id)
        .await?
        .is_none()
    {
        return Err(Error::SupplierNotFound);
    }

    let date = Local::now().format("%Y%m%d").to_string();
    let number = db::next_number(db, company_id, &date).await?;

    // Receiving stocks the variants and updates their cost, so they must be the
    // company's.
    for variant in new.items.iter().filter_map(|item| item.variant_id) {
        if products::variant_for_company(db, company_id, variant)
            .await?
            .is_none()
        {
            return Err(Error::VariantNotFound);
        }
    }
    let subtotal = |item: &Item<'_>| item.unit_cost * Decimal::from(item.quantity);
    let total = new.items.iter().map(subtotal).sum();

    let mut tx = db.begin().await?;
    let mut order = db::create(
        &mut *tx,
        &db::NewPurchaseOrder {
            company_id,
            branch_id: actor.branch_id,
            supplier_id: new.supplier_id,
            po_number: &number,
            notes: new.notes,
            total_amount: total,
            ordered_at: Utc::now(),
        },
    )
    .await?;
    let mut items = Vec::with_capacity(new.items.len());
    for item in new.items {
        let id = db::create_item(
            &mut *tx,
            &db::NewItem {
                purchase_order_id: order.id,
                product_variant_id: item.variant_id,
                sku: item.sku,
                variant_name: item.variant_name,
                quantity: item.quantity,
                unit_cost: item.unit_cost,
                subtotal: subtotal(item),
            },
        )
        .await?;
        items.push(PurchaseOrderItem {
            id,
            product_variant_id: item.variant_id,
            sku: item.sku.to_owned(),
            variant_name: item.variant_name.to_owned(),
            quantity: i32::try_from(item.quantity).unwrap_or_default(),
            received_quantity: 0,
            unit_cost: item.unit_cost,
            subtotal: subtotal(item),
        });
    }
    tx.commit().await?;

    order.total_amount = total;
    Ok(WithItems { order, items })
}

/// Adds received goods to the branch's stock and records what they cost.
async fn stock_in(
    conn: &mut PgConnection,
    order: &PurchaseOrder,
    variant_id: i64,
    unit_cost: Decimal,
    quantity: i64,
) -> sqlx::Result<()> {
    let current = stock::lock(conn, variant_id, order.branch_id).await?;
    let before = i64::from(current.quantity);
    let after = before + quantity;
    stock::record_movement(
        &mut *conn,
        &NewMovement {
            variant_id,
            branch_id: order.branch_id,
            kind: MovementKind::In,
            quantity,
            stock_before: before,
            stock_after: after,
            unit_cost: Some(unit_cost),
            reference_type: Some("purchase_order"),
            reference_id: Some(order.id),
            note: None,
            created_by: None,
        },
    )
    .await?;
    stock::set_quantity(&mut *conn, variant_id, order.branch_id, after).await?;
    if unit_cost > Decimal::ZERO
        && products::variant_for_company(&mut *conn, order.company_id, variant_id)
            .await?
            .is_some()
    {
        products::set_last_purchase_cost(&mut *conn, variant_id, unit_cost).await?;
    }
    Ok(())
}

/// Takes in a delivery, whole or in part. The order and each stock row are locked:
/// a double receipt, or a receipt racing a sale, must not double-count or lose
/// stock. Stock is locked in variant order, as in a sale, so the two can't deadlock.
pub async fn receive(
    db: &PgPool,
    company_id: CompanyId,
    id: i64,
    received: &[ReceivedItem],
) -> Result<WithItems> {
    let mut tx = db.begin().await?;
    let mut order = db::lock(&mut *tx, company_id, id)
        .await?
        .ok_or(Error::NotFound)?;
    if matches!(
        order.status,
        PurchaseOrderStatus::Cancelled | PurchaseOrderStatus::Received
    ) {
        return Err(Error::NotReceivable);
    }

    let mut items = db::items_of(&mut *tx, order.id).await?;
    let index: HashMap<i64, usize> = items.iter().enumerate().map(|(i, it)| (it.id, i)).collect();
    let mut lines = received
        .iter()
        .map(|line| {
            let position = index.get(&line.item_id).ok_or(Error::UnknownItem)?;
            Ok((*position, line.quantity))
        })
        .collect::<Result<Vec<_>>>()?;
    lines.sort_by_key(|(position, _)| items[*position].product_variant_id);
    for (position, quantity) in lines {
        let item = &mut items[position];
        if let Some(variant_id) = item.product_variant_id.filter(|_| quantity > 0) {
            stock_in(&mut tx, &order, variant_id, item.unit_cost, quantity).await?;
        }
        let total = (i64::from(item.received_quantity) + quantity).min(i64::from(item.quantity));
        db::set_received(&mut *tx, item.id, total).await?;
        item.received_quantity = i32::try_from(total).unwrap_or_default();
    }

    if items.iter().all(|i| i.received_quantity >= i.quantity) {
        order.status = PurchaseOrderStatus::Received;
        order.received_at = Some(Utc::now());
    } else if items.iter().any(|i| i.received_quantity > 0) {
        order.status = PurchaseOrderStatus::Partial;
    }
    db::set_status(&mut *tx, &order).await?;
    tx.commit().await?;

    let items = db::items_of(db, order.id).await?;
    Ok(WithItems { order, items })
}
