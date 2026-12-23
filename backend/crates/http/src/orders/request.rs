//! What clients send, and the checks on it.

use nexpos_app::orders;
use nexpos_domain::status::FulfillmentStatus;
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::{
    AppError, AppResult,
    extract::{Rule, Validator},
};

pub(super) const FULFILLMENT_TYPES: &str = "counter delivery";
const FULFILLMENT_STATUSES: &str = "pending processing shipped delivered";
const PAYMENT_METHODS: &str = "cash debit_card credit_card e_wallet bank_transfer qris";

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct ItemInput {
    pub(super) product_variant_id: Option<i64>,
    pub(super) quantity: Option<i64>,
    #[serde(deserialize_with = "crate::money::deserialize")]
    pub(super) discount_amount: Decimal,
}

impl ItemInput {
    fn quantity(&self) -> i64 {
        self.quantity.unwrap_or(0)
    }
}

/// The items as the use cases take them, after `check_items`.
pub(super) fn items(input: &[ItemInput]) -> AppResult<Vec<orders::Item>> {
    input
        .iter()
        .map(|item| {
            Ok(orders::Item {
                variant_id: item
                    .product_variant_id
                    .ok_or_else(|| AppError::bad_request("Product variant is required"))?,
                quantity: item.quantity(),
                discount: item.discount_amount,
            })
        })
        .collect()
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct PaymentInput {
    pub(super) method: Option<String>,
    #[serde(deserialize_with = "crate::money::deserialize")]
    pub(super) amount: Decimal,
    pub(super) reference_no: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct CreateRequest {
    pub(super) customer_id: Option<i64>,
    pub(super) fulfillment_type: Option<String>,
    pub(super) shipping_address: Option<String>,
    pub(super) items: Option<Vec<ItemInput>>,
    pub(super) payments: Option<Vec<PaymentInput>>,
    pub(super) notes: Option<String>,
    #[serde(deserialize_with = "deserialize_uuid")]
    pub(super) offline_id: Option<String>,
    pub(super) promo_code: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct UpdateRequest {
    pub(super) customer_id: Option<i64>,
    pub(super) fulfillment_type: Option<String>,
    pub(super) shipping_address: Option<String>,
    pub(super) items: Option<Vec<ItemInput>>,
    pub(super) notes: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct PreviewRequest {
    pub(super) items: Option<Vec<ItemInput>>,
    pub(super) promo_code: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct AddPaymentRequest {
    pub(super) payments: Option<Vec<PaymentInput>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct CompleteRequest {
    fulfillment_status: Option<String>,
}

impl CompleteRequest {
    pub(super) fn fulfillment_status(&self) -> AppResult<Option<FulfillmentStatus>> {
        let status = self.fulfillment_status.as_deref();
        Validator::new()
            .optional(
                "fulfillment_status",
                status,
                &[Rule::OneOf(FULFILLMENT_STATUSES)],
            )
            .finish()?;
        Ok(status.and_then(|text| text.parse().ok()))
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct ReasonRequest {
    pub(super) reason: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct RefundRequest {
    pub(super) payment_id: Option<i64>,
    #[serde(deserialize_with = "crate::money::deserialize")]
    pub(super) amount: Decimal,
    pub(super) refund_reason: Option<String>,
}

/// The payments as the use cases take them, after `check_payments`.
pub(super) fn payments(input: &[PaymentInput]) -> Vec<orders::NewPayment<'_>> {
    input
        .iter()
        .map(|p| orders::NewPayment {
            method: p.method.as_deref().unwrap_or_default(),
            amount: p.amount,
            reference_no: p.reference_no.as_deref(),
        })
        .collect()
}

/// `*uuid.UUID`: canonical text, or Go's bad-body error for anything else.
pub(super) fn deserialize_uuid<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<String>, D::Error> {
    let raw: Option<String> = Option::deserialize(d)?;
    raw.map(|text| {
        uuid::Uuid::parse_str(&text)
            .map(|id| id.to_string())
            .map_err(|_| serde::de::Error::custom(crate::money::INVALID_DECIMAL))
    })
    .transpose()
}

pub(super) fn check_items(v: &mut Validator, items: &[ItemInput]) {
    for item in items {
        v.int("quantity", item.quantity(), &[Rule::Required, Rule::Min(1)]);
        v.decimal(
            "discount_amount",
            item.discount_amount,
            &[Rule::NotNegative],
        );
    }
}

pub(super) fn check_payments(v: &mut Validator, payments: &[PaymentInput]) {
    for payment in payments {
        v.field(
            "method",
            payment.method.as_deref().unwrap_or_default(),
            &[Rule::Required, Rule::OneOf(PAYMENT_METHODS)],
        );
        v.decimal("amount", payment.amount, &[Rule::Required, Rule::Positive]);
    }
}

pub(super) fn check_reason(req: &ReasonRequest) -> AppResult<&str> {
    let reason = req.reason.as_deref().unwrap_or_default();
    Validator::new()
        .field("reason", reason, &[Rule::Required])
        .finish()?;
    Ok(reason)
}
