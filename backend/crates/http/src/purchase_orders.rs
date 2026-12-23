//! `/api/v1/purchase-orders`: same requests, responses, and errors as the Go
//! `PurchaseOrderHandler` and `PurchaseOrderService`. The flows are in
//! `nexpos_app::purchase_orders`.
//!
//! The order goes to the branch the user works in (`AuthUser::branch_id`), not to
//! `branch_id` in the body.

use axum::{
    Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use nexpos_app::purchase_orders::{self, Item, NewPurchaseOrder, ReceivedItem, WithItems};
use nexpos_db::{
    purchase_orders::{self as db, PurchaseOrder, PurchaseOrderItem},
    suppliers::{self, SupplierContact},
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    AppError, AppResult, AppState,
    access::{Can, PurchasingManage},
    envelope::{Pagination, Reply, success, success_with_pagination},
    extract::{JsonBody, Rule, Validator},
    params::{QueryParams, RawId, parse_id},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/purchase-orders", get(list).post(create))
        .route("/api/v1/purchase-orders/{id}", get(show))
        .route("/api/v1/purchase-orders/{id}/receive", post(receive))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CreateItem {
    product_variant_id: Option<i64>,
    sku: Option<String>,
    variant_name: Option<String>,
    quantity: Option<i64>,
    #[serde(deserialize_with = "crate::money::deserialize")]
    unit_cost: Decimal,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CreateRequest {
    branch_id: Option<i64>,
    supplier_id: Option<i64>,
    notes: Option<String>,
    items: Option<Vec<CreateItem>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ReceiveItem {
    item_id: Option<i64>,
    received_quantity: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ReceiveRequest {
    items: Option<Vec<ReceiveItem>>,
}

#[derive(Serialize)]
struct ItemResponse {
    id: i64,
    product_variant_id: Option<i64>,
    sku: String,
    variant_name: String,
    quantity: i32,
    received_quantity: i32,
    #[serde(serialize_with = "crate::money::serialize")]
    unit_cost: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    subtotal: Decimal,
}

impl From<PurchaseOrderItem> for ItemResponse {
    fn from(i: PurchaseOrderItem) -> Self {
        Self {
            id: i.id,
            product_variant_id: i.product_variant_id,
            sku: i.sku,
            variant_name: i.variant_name,
            quantity: i.quantity,
            received_quantity: i.received_quantity,
            unit_cost: i.unit_cost,
            subtotal: i.subtotal,
        }
    }
}

#[derive(Serialize)]
struct SupplierResponse {
    id: i64,
    name: String,
    contact_name: Option<String>,
    phone: Option<String>,
}

impl From<&SupplierContact> for SupplierResponse {
    fn from(s: &SupplierContact) -> Self {
        Self {
            id: s.id,
            name: s.name.clone(),
            contact_name: s.contact_name.clone(),
            phone: s.phone.clone(),
        }
    }
}

#[derive(Serialize)]
struct PurchaseOrderResponse {
    id: i64,
    branch_id: i64,
    supplier_id: i64,
    po_number: String,
    status: &'static str,
    notes: Option<String>,
    #[serde(serialize_with = "crate::money::serialize")]
    total_amount: Decimal,
    #[serde(serialize_with = "crate::time::serialize_some")]
    ordered_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "crate::time::serialize_some")]
    received_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "crate::time::serialize_some")]
    cancelled_at: Option<DateTime<Utc>>,
    /// Only on reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    supplier: Option<SupplierResponse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    items: Option<Vec<ItemResponse>>,
    #[serde(serialize_with = "crate::time::serialize")]
    created_at: DateTime<Utc>,
    #[serde(serialize_with = "crate::time::serialize")]
    updated_at: DateTime<Utc>,
}

fn response(po: PurchaseOrder, items: Option<Vec<ItemResponse>>) -> PurchaseOrderResponse {
    PurchaseOrderResponse {
        id: po.id,
        branch_id: po.branch_id,
        supplier_id: po.supplier_id,
        po_number: po.po_number,
        status: po.status.as_str(),
        notes: po.notes,
        total_amount: po.total_amount,
        ordered_at: po.ordered_at,
        received_at: po.received_at,
        cancelled_at: po.cancelled_at,
        supplier: None,
        items,
        created_at: po.created_at,
        updated_at: po.updated_at,
    }
}

impl PurchaseOrderResponse {
    fn placed_with(mut self, contacts: &[SupplierContact]) -> Self {
        self.supplier = contacts
            .iter()
            .find(|c| c.id == self.supplier_id)
            .map(SupplierResponse::from);
        self
    }
}

impl From<WithItems> for PurchaseOrderResponse {
    fn from(po: WithItems) -> Self {
        response(
            po.order,
            Some(po.items.into_iter().map(ItemResponse::from).collect()),
        )
    }
}

/// The "not found" ones become "Purchase order not found not found", as in Go (see
/// `branches::not_found`).
impl From<purchase_orders::Error> for AppError {
    fn from(err: purchase_orders::Error) -> Self {
        use purchase_orders::Error;
        match err {
            Error::NotFound | Error::SupplierNotFound | Error::VariantNotFound => {
                Self::not_found(err.to_string())
            }
            Error::NotReceivable | Error::UnknownItem => Self::bad_request(err.to_string()),
            Error::Database(err) => err.into(),
        }
    }
}

async fn list(
    State(state): State<AppState>,
    Can(user, _): Can<PurchasingManage>,
    query: QueryParams,
) -> AppResult<Reply<Vec<PurchaseOrderResponse>>> {
    let (page, per_page) = query.page();
    let (rows, total) = db::list(
        &state.db,
        user.company_id,
        query.get("status"),
        query.int("supplier_id"),
        per_page,
        (page - 1) * per_page,
    )
    .await?;
    let supplier_ids: Vec<i64> = rows.iter().map(|po| po.supplier_id).collect();
    let contacts = suppliers::contacts(&state.db, user.company_id, &supplier_ids).await?;
    Ok(success_with_pagination(
        StatusCode::OK,
        "Purchase orders retrieved",
        rows.into_iter()
            .map(|po| response(po, None).placed_with(&contacts))
            .collect(),
        Pagination::new(total, page, per_page, 0),
        None,
    ))
}

async fn show(
    State(state): State<AppState>,
    Can(user, _): Can<PurchasingManage>,
    RawId(id): RawId,
) -> AppResult<Reply<PurchaseOrderResponse>> {
    let id = parse_id(&id, "purchase order")?;
    let po = db::get(&state.db, user.company_id, id)
        .await?
        .ok_or(purchase_orders::Error::NotFound)?;
    let items = db::items_of(&state.db, po.id).await?;
    let contacts = suppliers::contacts(&state.db, user.company_id, &[po.supplier_id]).await?;
    Ok(success(
        StatusCode::OK,
        "Purchase order retrieved successfully",
        response(
            po,
            Some(items.into_iter().map(ItemResponse::from).collect()),
        )
        .placed_with(&contacts),
    ))
}

async fn create(
    State(state): State<AppState>,
    Can(user, _): Can<PurchasingManage>,
    JsonBody(req): JsonBody<CreateRequest>,
) -> AppResult<Reply<PurchaseOrderResponse>> {
    let supplier_id = req.supplier_id.unwrap_or(0);
    let mut v = Validator::new();
    v.int("branch_id", req.branch_id.unwrap_or(0), &[Rule::Required])
        .int("supplier_id", supplier_id, &[Rule::Required])
        .list("items", req.items.as_ref().map(Vec::len));
    let items = req.items.as_deref().unwrap_or_default();
    for item in items {
        v.field(
            "sku",
            item.sku.as_deref().unwrap_or_default(),
            &[Rule::Required, Rule::Max(100)],
        )
        .field(
            "variant_name",
            item.variant_name.as_deref().unwrap_or_default(),
            &[Rule::Required, Rule::Max(255)],
        )
        .int(
            "quantity",
            item.quantity.unwrap_or(0),
            &[Rule::Required, Rule::Min(1)],
        )
        .decimal("unit_cost", item.unit_cost, &[Rule::Min(0)]);
    }
    v.finish()?;

    let items: Vec<Item<'_>> = items
        .iter()
        .map(|item| Item {
            variant_id: item.product_variant_id,
            sku: item.sku.as_deref().unwrap_or_default(),
            variant_name: item.variant_name.as_deref().unwrap_or_default(),
            quantity: item.quantity.unwrap_or(0),
            unit_cost: item.unit_cost,
        })
        .collect();
    let created = purchase_orders::create(
        &state.db,
        user.actor()?,
        &NewPurchaseOrder {
            supplier_id,
            notes: req.notes.as_deref(),
            items: &items,
        },
    )
    .await?;
    Ok(success(
        StatusCode::CREATED,
        "Purchase order created successfully",
        created.into(),
    ))
}

async fn receive(
    State(state): State<AppState>,
    Can(user, _): Can<PurchasingManage>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<ReceiveRequest>,
) -> AppResult<Reply<PurchaseOrderResponse>> {
    let id = parse_id(&id, "purchase order")?;
    let mut v = Validator::new();
    v.list("items", req.items.as_ref().map(Vec::len));
    let lines = req.items.as_deref().unwrap_or_default();
    for line in lines {
        v.int("item_id", line.item_id.unwrap_or(0), &[Rule::Required])
            .int(
                "received_quantity",
                line.received_quantity.unwrap_or(0),
                &[Rule::Min(0)],
            );
    }
    v.finish()?;

    let lines: Vec<ReceivedItem> = lines
        .iter()
        .map(|line| ReceivedItem {
            item_id: line.item_id.unwrap_or(0),
            quantity: line.received_quantity.unwrap_or(0),
        })
        .collect();
    let received = purchase_orders::receive(&state.db, user.company_id, id, &lines).await?;
    Ok(success(
        StatusCode::OK,
        "Purchase order received successfully",
        received.into(),
    ))
}
