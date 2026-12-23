//! The receipt saved when an order completes, and showing it again.

use axum::{extract::State, http::StatusCode};
use chrono::{DateTime, Utc};
use nexpos_db::{
    CompanyId,
    receipts::{self, NewReceipt, Receipt},
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::response::OrderResponse;
use crate::{
    AppError, AppResult, AppState,
    access::{Can, OrdersView},
    envelope::{Reply, success},
    params::RawId,
};

#[derive(Serialize, Deserialize)]
struct ReceiptItem {
    product_name: String,
    variant_name: Option<String>,
    sku: String,
    quantity: i64,
    #[serde(
        serialize_with = "crate::money::serialize",
        deserialize_with = "crate::money::deserialize"
    )]
    unit_price: Decimal,
    #[serde(
        serialize_with = "crate::money::serialize",
        deserialize_with = "crate::money::deserialize"
    )]
    discount: Decimal,
    #[serde(
        serialize_with = "crate::money::serialize",
        deserialize_with = "crate::money::deserialize"
    )]
    tax: Decimal,
    #[serde(
        serialize_with = "crate::money::serialize",
        deserialize_with = "crate::money::deserialize"
    )]
    subtotal: Decimal,
}

#[derive(Serialize, Deserialize)]
struct ReceiptPayment {
    method: String,
    #[serde(
        serialize_with = "crate::money::serialize",
        deserialize_with = "crate::money::deserialize"
    )]
    amount: Decimal,
    reference_no: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ReceiptResponse {
    id: i64,
    company_id: CompanyId,
    order_id: i64,
    order_no: String,
    cashier_id: i64,
    cashier_name: String,
    customer_id: Option<i64>,
    customer_name: Option<String>,
    items: Vec<ReceiptItem>,
    payments: Vec<ReceiptPayment>,
    #[serde(serialize_with = "crate::money::serialize")]
    total_amount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    total_discount: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    total_tax: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    grand_total: Decimal,
    notes: Option<String>,
    #[serde(serialize_with = "crate::time::serialize")]
    completed_at: DateTime<Utc>,
    #[serde(serialize_with = "crate::time::serialize")]
    created_at: DateTime<Utc>,
}

impl TryFrom<Receipt> for ReceiptResponse {
    type Error = serde_json::Error;

    fn try_from(r: Receipt) -> Result<Self, Self::Error> {
        Ok(Self {
            items: serde_json::from_str(&r.items)?,
            payments: serde_json::from_str(&r.payments)?,
            id: r.id,
            company_id: r.company_id,
            order_id: r.order_id,
            order_no: r.order_no,
            cashier_id: r.cashier_id,
            cashier_name: r.cashier_name,
            customer_id: r.customer_id,
            customer_name: r.customer_name,
            total_amount: r.total_amount,
            total_discount: r.total_discount,
            total_tax: r.total_tax,
            grand_total: r.grand_total,
            notes: r.notes,
            completed_at: r.completed_at,
            created_at: r.created_at,
        })
    }
}

pub(super) async fn save_receipt(
    db: &PgPool,
    company_id: CompanyId,
    o: &OrderResponse,
) -> anyhow::Result<()> {
    let items: Vec<ReceiptItem> = o
        .items
        .iter()
        .map(|i| ReceiptItem {
            product_name: i.product_name.clone(),
            variant_name: i.variant_name.clone(),
            sku: i.sku.clone(),
            quantity: i64::from(i.quantity),
            unit_price: i.unit_price,
            discount: i.discount_amount,
            tax: i.tax_amount,
            subtotal: i.subtotal,
        })
        .collect();
    let payments: Vec<ReceiptPayment> = o
        .payments
        .iter()
        .map(|p| ReceiptPayment {
            method: p.method.clone(),
            amount: p.amount,
            reference_no: p.reference_no.clone(),
        })
        .collect();
    receipts::save(
        db,
        &NewReceipt {
            company_id,
            order_id: o.id,
            order_no: &o.order_no,
            cashier_id: o.cashier_id,
            cashier_name: &o.cashier_name,
            customer_id: o.customer_id,
            customer_name: o.customer_name.as_deref(),
            items: &serde_json::to_string(&items)?,
            payments: &serde_json::to_string(&payments)?,
            total_amount: o.total_amount,
            total_discount: o.total_discount,
            total_tax: o.total_tax,
            grand_total: o.grand_total,
            notes: o.notes.as_deref(),
            completed_at: o.completed_at.unwrap_or_else(Utc::now),
        },
    )
    .await?;
    Ok(())
}

pub(super) async fn receipt(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersView>,
    RawId(id): RawId,
) -> AppResult<Reply<ReceiptResponse>> {
    let id = super::find(&state, &user, &id).await?;
    let row = receipts::by_order(&state.db, user.company_id, id)
        .await?
        .ok_or_else(|| AppError::not_found("receipt"))?;
    let response = ReceiptResponse::try_from(row).map_err(|e| AppError::Internal(e.into()))?;
    Ok(success(
        StatusCode::OK,
        "Receipt retrieved successfully",
        response,
    ))
}
