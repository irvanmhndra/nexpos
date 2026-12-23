//! `/api/v1/stock-opnames`: same requests, responses, and errors as the Go
//! `StockOpnameHandler` and `StockOpnameService`. The flows are in
//! `nexpos_app::stock_opnames`.

use axum::{
    Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch, post},
};
use chrono::{DateTime, Utc};
use nexpos_app::stock_opnames::{self, Count, NewOpname};
use nexpos_db::{
    CompanyId,
    stock_opnames::{self as db, StockOpname, StockOpnameItem},
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::{
    AppError, AppResult, AppState,
    access::{Can, InventoryAdjust},
    envelope::{Pagination, Reply, success, success_with_pagination},
    extract::{JsonBody, Rule, Validator},
    params::{QueryParams, RawId, RawItemIds, parse_id},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/stock-opnames", get(list).post(create))
        .route("/api/v1/stock-opnames/{id}", get(show))
        .route("/api/v1/stock-opnames/{id}/items", patch(bulk_update_items))
        .route(
            "/api/v1/stock-opnames/{id}/items/{itemId}",
            patch(update_item),
        )
        .route("/api/v1/stock-opnames/{id}/complete", post(complete))
        .route("/api/v1/stock-opnames/{id}/cancel", post(cancel))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CreateRequest {
    branch_id: Option<i64>,
    notes: Option<String>,
    category_id: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct UpdateItemRequest {
    counted_stock: Option<i64>,
    notes: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BulkItem {
    item_id: Option<i64>,
    counted_stock: Option<i64>,
    notes: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BulkRequest {
    items: Option<Vec<BulkItem>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CompleteRequest {
    notes: Option<String>,
}

#[derive(Serialize)]
struct ItemResponse {
    id: i64,
    stock_opname_id: i64,
    product_variant_id: i64,
    sku: String,
    product_name: String,
    variant_name: String,
    system_stock: i32,
    counted_stock: Option<i32>,
    variance_qty: i32,
    #[serde(serialize_with = "crate::money::serialize")]
    unit_cost: Decimal,
    #[serde(serialize_with = "crate::money::serialize")]
    variance_value: Decimal,
    notes: Option<String>,
    #[serde(serialize_with = "crate::time::serialize_some")]
    counted_at: Option<DateTime<Utc>>,
}

impl From<StockOpnameItem> for ItemResponse {
    fn from(i: StockOpnameItem) -> Self {
        Self {
            id: i.id,
            stock_opname_id: i.stock_opname_id,
            product_variant_id: i.product_variant_id,
            sku: i.sku,
            product_name: i.product_name,
            variant_name: i.variant_name,
            system_stock: i.system_stock,
            counted_stock: i.counted_stock,
            variance_qty: i.variance_qty,
            unit_cost: i.unit_cost,
            variance_value: i.variance_value,
            notes: i.notes,
            counted_at: i.counted_at,
        }
    }
}

#[derive(Serialize)]
struct OpnameResponse {
    id: i64,
    branch_id: i64,
    opname_number: String,
    status: &'static str,
    notes: Option<String>,
    total_items: i64,
    counted_items: i64,
    total_variance_qty: i32,
    #[serde(serialize_with = "crate::money::serialize")]
    total_variance_value: Decimal,
    started_by: Option<i64>,
    completed_by: Option<i64>,
    #[serde(serialize_with = "crate::time::serialize")]
    started_at: DateTime<Utc>,
    #[serde(serialize_with = "crate::time::serialize_some")]
    completed_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "crate::time::serialize_some")]
    cancelled_at: Option<DateTime<Utc>>,
    #[serde(serialize_with = "crate::time::serialize")]
    created_at: DateTime<Utc>,
    #[serde(serialize_with = "crate::time::serialize")]
    updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    items: Option<Vec<ItemResponse>>,
}

fn response(o: StockOpname, stats: (i64, i64), items: Option<Vec<ItemResponse>>) -> OpnameResponse {
    OpnameResponse {
        id: o.id,
        branch_id: o.branch_id,
        opname_number: o.opname_number,
        status: o.status.as_str(),
        notes: o.notes,
        total_items: stats.0,
        counted_items: stats.1,
        total_variance_qty: o.total_variance_qty,
        total_variance_value: o.total_variance_value,
        started_by: o.started_by,
        completed_by: o.completed_by,
        started_at: o.started_at,
        completed_at: o.completed_at,
        cancelled_at: o.cancelled_at,
        created_at: o.created_at,
        updated_at: o.updated_at,
        items,
    }
}

/// The "not found" ones become "Stock opname not found not found", as in Go (see
/// `branches::not_found`).
impl From<stock_opnames::Error> for AppError {
    fn from(err: stock_opnames::Error) -> Self {
        use stock_opnames::Error;
        match err {
            Error::NotFound | Error::ItemNotFound => Self::not_found(err.to_string()),
            Error::UnknownLine
            | Error::NothingToCount
            | Error::NotEditable
            | Error::NotInProgress
            | Error::NotCancellable => Self::bad_request(err.to_string()),
            Error::Branch(err) => err.into(),
            Error::Database(err) => err.into(),
        }
    }
}

async fn load(db: &PgPool, company_id: CompanyId, id: i64) -> AppResult<OpnameResponse> {
    let opname = db::get(db, company_id, id)
        .await?
        .ok_or(stock_opnames::Error::NotFound)?;
    let items = db::items_of(db, opname.id).await?;
    let stats = db::item_stats(db, &[opname.id]).await?;
    Ok(response(
        opname,
        stats.get(&id).copied().unwrap_or_default(),
        Some(items.into_iter().map(ItemResponse::from).collect()),
    ))
}

async fn create(
    State(state): State<AppState>,
    Can(user, _): Can<InventoryAdjust>,
    JsonBody(req): JsonBody<CreateRequest>,
) -> AppResult<Reply<OpnameResponse>> {
    let branch_id = req.branch_id.unwrap_or(0);
    Validator::new()
        .int("branch_id", branch_id, &[Rule::Required])
        .finish()?;
    let id = stock_opnames::create(
        &state.db,
        user.actor()?,
        &NewOpname {
            branch_id,
            notes: req.notes.as_deref(),
            category_id: req.category_id,
        },
    )
    .await?;

    let opname = load(&state.db, user.company_id, id).await?;
    Ok(success(
        StatusCode::CREATED,
        "Stock opname created successfully",
        opname,
    ))
}

async fn show(
    State(state): State<AppState>,
    Can(user, _): Can<InventoryAdjust>,
    RawId(id): RawId,
) -> AppResult<Reply<OpnameResponse>> {
    let id = parse_id(&id, "stock opname")?;
    let opname = load(&state.db, user.company_id, id).await?;
    Ok(success(
        StatusCode::OK,
        "Stock opname retrieved successfully",
        opname,
    ))
}

async fn list(
    State(state): State<AppState>,
    Can(user, _): Can<InventoryAdjust>,
    query: QueryParams,
) -> AppResult<Reply<Vec<OpnameResponse>>> {
    let (page, per_page) = query.page();
    let (rows, total) = db::list(
        &state.db,
        user.company_id,
        query.get("status"),
        query.int("branch_id"),
        per_page,
        (page - 1) * per_page,
    )
    .await?;
    let ids: Vec<i64> = rows.iter().map(|o| o.id).collect();
    let stats = db::item_stats(&state.db, &ids).await?;
    let data = rows
        .into_iter()
        .map(|o| {
            let counts = stats.get(&o.id).copied().unwrap_or_default();
            response(o, counts, None)
        })
        .collect();
    Ok(success_with_pagination(
        StatusCode::OK,
        "Stock opnames retrieved",
        data,
        Pagination::new(total, page, per_page, 0),
        None,
    ))
}

async fn update_item(
    State(state): State<AppState>,
    Can(user, _): Can<InventoryAdjust>,
    RawItemIds(id, item_id): RawItemIds,
    JsonBody(req): JsonBody<UpdateItemRequest>,
) -> AppResult<Reply<ItemResponse>> {
    let id = parse_id(&id, "stock opname")?;
    let item_id = parse_id(&item_id, "item")?;
    let counted = req.counted_stock.unwrap_or(0);
    Validator::new()
        .int("counted_stock", counted, &[Rule::Min(0)])
        .finish()?;

    let item = stock_opnames::count_item(
        &state.db,
        user.actor()?,
        id,
        Count {
            item_id,
            counted,
            notes: req.notes,
        },
    )
    .await?;
    Ok(success(
        StatusCode::OK,
        "Stock opname item updated successfully",
        item.into(),
    ))
}

async fn bulk_update_items(
    State(state): State<AppState>,
    Can(user, _): Can<InventoryAdjust>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<BulkRequest>,
) -> AppResult<Reply<OpnameResponse>> {
    let id = parse_id(&id, "stock opname")?;
    let mut v = Validator::new();
    v.list("items", req.items.as_ref().map(Vec::len));
    let lines = req.items.unwrap_or_default();
    for line in &lines {
        v.int("item_id", line.item_id.unwrap_or(0), &[Rule::Required])
            .int(
                "counted_stock",
                line.counted_stock.unwrap_or(0),
                &[Rule::Min(0)],
            );
    }
    v.finish()?;

    let counts = lines
        .into_iter()
        .map(|line| Count {
            item_id: line.item_id.unwrap_or(0),
            counted: line.counted_stock.unwrap_or(0),
            notes: line.notes,
        })
        .collect();
    stock_opnames::count_items(&state.db, user.actor()?, id, counts).await?;

    let opname = load(&state.db, user.company_id, id).await?;
    Ok(success(
        StatusCode::OK,
        "Stock opname items updated successfully",
        opname,
    ))
}

async fn complete(
    State(state): State<AppState>,
    Can(user, _): Can<InventoryAdjust>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<CompleteRequest>,
) -> AppResult<Reply<OpnameResponse>> {
    let id = parse_id(&id, "stock opname")?;
    stock_opnames::complete(&state.db, user.actor()?, id, req.notes).await?;

    let opname = load(&state.db, user.company_id, id).await?;
    Ok(success(
        StatusCode::OK,
        "Stock opname completed successfully",
        opname,
    ))
}

async fn cancel(
    State(state): State<AppState>,
    Can(user, _): Can<InventoryAdjust>,
    RawId(id): RawId,
) -> AppResult<Reply<OpnameResponse>> {
    let id = parse_id(&id, "stock opname")?;
    stock_opnames::cancel(&state.db, user.company_id, id).await?;

    let opname = load(&state.db, user.company_id, id).await?;
    Ok(success(
        StatusCode::OK,
        "Stock opname cancelled successfully",
        opname,
    ))
}
