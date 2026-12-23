//! What clients get back, assembled from an order and what belongs to it.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use nexpos_app::orders::Preview;
use nexpos_db::{
    CompanyId,
    orders::{self as db, Order, OrderItem, Payment},
};
use nexpos_domain::status::{OrderStatus, PaymentState};
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::Value;
use sqlx::PgPool;

use crate::{AppResult, products::go_numbers};

#[derive(Serialize)]
pub(super) struct ItemResponse {
    pub(super) id: i64,
    pub(super) product_id: Option<i64>,
    pub(super) product_variant_id: Option<i64>,
    pub(super) sku: String,
    pub(super) product_name: String,
    pub(super) variant_name: Option<String>,
    pub(super) variant_attributes: Option<Value>,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) unit_price: Decimal,
    /// Left out, like `cogs_amount`, for who may not see costs.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::money::serialize_some"
    )]
    pub(super) unit_cost: Option<Decimal>,
    pub(super) quantity: i32,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) discount_amount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) tax_amount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) subtotal: Decimal,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::money::serialize_some"
    )]
    pub(super) cogs_amount: Option<Decimal>,
}

impl ItemResponse {
    fn new(i: OrderItem, costs: bool) -> Self {
        Self {
            id: i.id,
            product_id: i.product_id,
            product_variant_id: i.product_variant_id,
            sku: i.sku,
            product_name: i.product_name,
            variant_name: i.variant_name,
            variant_attributes: i.variant_attributes.map(|a| go_numbers(a.0)),
            unit_price: i.unit_price,
            unit_cost: costs.then_some(i.unit_cost),
            quantity: i.quantity,
            discount_amount: i.discount_amount,
            tax_amount: i.tax_amount,
            subtotal: i.subtotal,
            cogs_amount: costs.then_some(i.cogs_amount),
        }
    }
}

#[derive(Serialize)]
pub(super) struct PaymentResponse {
    pub(super) id: i64,
    pub(super) method: String,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) amount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) change_amount: Decimal,
    pub(super) reference_no: Option<String>,
    pub(super) status: &'static str,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) refunded_amount: Decimal,
    #[serde(
        serialize_with = "crate::time::serialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) refunded_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) refund_reason: Option<String>,
    #[serde(serialize_with = "crate::time::serialize")]
    pub(super) paid_at: DateTime<Utc>,
}

impl From<Payment> for PaymentResponse {
    fn from(p: Payment) -> Self {
        Self {
            id: p.id,
            method: p.method,
            amount: p.amount,
            change_amount: p.change_amount,
            reference_no: p.reference_no,
            status: p.status.as_str(),
            refunded_amount: p.refunded_amount,
            refunded_at: p.refunded_at,
            refund_reason: p.refund_reason,
            paid_at: p.paid_at,
        }
    }
}

#[derive(Serialize)]
pub(super) struct AppliedPromotion {
    pub(super) id: i64,
    pub(super) code: String,
    pub(super) name: String,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) discount_amount: Decimal,
}

#[derive(Serialize)]
pub(super) struct OrderResponse {
    pub(super) id: i64,
    pub(super) order_no: String,
    pub(super) customer_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) customer_name: Option<String>,
    pub(super) cashier_id: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) cashier_name: String,
    pub(super) status: &'static str,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) total_amount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) total_discount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) total_tax: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) grand_total: Decimal,
    pub(super) notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) applied_promotion: Option<AppliedPromotion>,
    pub(super) payment_status: &'static str,
    pub(super) fulfillment_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) fulfillment_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) shipping_address: Option<String>,
    #[serde(
        serialize_with = "crate::time::serialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) confirmed_at: Option<DateTime<Utc>>,
    #[serde(
        serialize_with = "crate::time::serialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) paid_at: Option<DateTime<Utc>>,
    #[serde(
        serialize_with = "crate::time::serialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) completed_at: Option<DateTime<Utc>>,
    #[serde(
        serialize_with = "crate::time::serialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) cancelled_at: Option<DateTime<Utc>>,
    #[serde(
        serialize_with = "crate::time::serialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) voided_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) cancel_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) void_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) offline_id: Option<String>,
    #[serde(
        serialize_with = "crate::time::serialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) synced_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) paid_amount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) balance_due: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) refunded_total: Decimal,
    pub(super) items: Vec<ItemResponse>,
    pub(super) payments: Vec<PaymentResponse>,
    #[serde(serialize_with = "crate::time::serialize")]
    pub(super) created_at: DateTime<Utc>,
    #[serde(serialize_with = "crate::time::serialize")]
    pub(super) updated_at: DateTime<Utc>,
}

/// The promotion saved on an order, as Go reads it back: nothing without a code.
pub(super) fn applied_promotion(saved: Option<&Value>) -> Option<AppliedPromotion> {
    let saved = saved?.as_object()?;
    let code = saved.get("code")?.as_str().filter(|c| !c.is_empty())?;
    let discount_amount = saved
        .get("discount_amount")
        .and_then(|value| match value {
            Value::Number(n) => Decimal::from_str(&n.to_string())
                .or_else(|_| Decimal::from_scientific(&n.to_string()))
                .ok(),
            Value::String(s) => Decimal::from_str(s).ok(),
            _ => None,
        })
        .unwrap_or_default();
    Some(AppliedPromotion {
        id: saved.get("id").and_then(Value::as_i64).unwrap_or(0),
        code: code.to_owned(),
        name: saved
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        discount_amount,
    })
}

/// Responses for a page of orders, with their items, payments, and names in one
/// query each.
pub(super) async fn responses(
    db: &PgPool,
    company_id: CompanyId,
    orders: Vec<Order>,
    costs: bool,
) -> AppResult<Vec<OrderResponse>> {
    let ids: Vec<i64> = orders.iter().map(|o| o.id).collect();
    let customer_ids: Vec<i64> = orders.iter().filter_map(|o| o.customer_id).collect();
    let cashier_ids: Vec<i64> = orders.iter().map(|o| o.cashier_id).collect();
    let mut items = db::items_by_order(db, &ids).await?;
    let mut payments = db::payments_by_order(db, &ids).await?;
    let customers = db::customer_names(db, company_id, &customer_ids).await?;
    let cashiers = db::user_names(db, company_id, &cashier_ids).await?;

    Ok(orders
        .into_iter()
        .map(|o| {
            let payments = payments.remove(&o.id).unwrap_or_default();
            let mut paid_amount = Decimal::ZERO;
            let mut refunded_total = Decimal::ZERO;
            for p in payments.iter().filter(|p| p.status != PaymentState::Failed) {
                paid_amount += p.amount - p.refunded_amount;
                refunded_total += p.refunded_amount;
            }
            OrderResponse {
                applied_promotion: applied_promotion(o.applied_promotions.as_ref().map(|a| &a.0)),
                customer_name: o.customer_id.and_then(|id| customers.get(&id).cloned()),
                cashier_name: cashiers.get(&o.cashier_id).cloned().unwrap_or_default(),
                balance_due: match o.status {
                    OrderStatus::Cancelled | OrderStatus::Voided => Decimal::ZERO,
                    _ => o.grand_total - paid_amount,
                },
                paid_amount,
                refunded_total,
                items: items
                    .remove(&o.id)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|i| ItemResponse::new(i, costs))
                    .collect(),
                payments: payments.into_iter().map(PaymentResponse::from).collect(),
                id: o.id,
                order_no: o.order_no,
                customer_id: o.customer_id,
                cashier_id: o.cashier_id,
                status: o.status.as_str(),
                total_amount: o.total_amount,
                total_discount: o.total_discount,
                total_tax: o.total_tax,
                grand_total: o.grand_total,
                notes: o.notes,
                payment_status: o.payment_status.as_str(),
                fulfillment_type: o.fulfillment_type.as_str(),
                fulfillment_status: o.fulfillment_status,
                shipping_address: o.shipping_address,
                confirmed_at: o.confirmed_at,
                paid_at: o.paid_at,
                completed_at: o.completed_at,
                cancelled_at: o.cancelled_at,
                voided_at: o.voided_at,
                cancel_reason: o.cancel_reason,
                void_reason: o.void_reason,
                offline_id: o.offline_id,
                synced_at: o.synced_at,
                created_at: o.created_at,
                updated_at: o.updated_at,
            }
        })
        .collect())
}

#[derive(Serialize)]
pub(super) struct PreviewResponse {
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) subtotal: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) item_discount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) promo_discount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) tax: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    pub(super) grand_total: Decimal,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) applied_promotion: Option<AppliedPromotion>,
}

impl From<Preview> for PreviewResponse {
    fn from(p: Preview) -> Self {
        Self {
            subtotal: p.subtotal,
            item_discount: p.item_discount,
            promo_discount: p.promo_discount,
            tax: p.tax,
            grand_total: p.grand_total,
            applied_promotion: p.promotion.map(|promo| AppliedPromotion {
                id: promo.id,
                code: promo.code,
                name: promo.name,
                discount_amount: p.promo_discount,
            }),
        }
    }
}
