//! `/api/v1/orders`: same requests, responses, and errors as the Go `OrderHandler`,
//! `OrderService`, and `ReceiptService`. What an order goes through is in
//! `nexpos_app::orders`.
//!
//! Go behavior kept for the web app: only the complete endpoint saves a receipt,
//! not auto-completion.

mod receipt;
mod request;
mod response;

use axum::{
    Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use nexpos_app::orders::{self, NewOrder, OrderChanges, Refund};
use nexpos_db::orders::{self as db, ListFilter};
use nexpos_domain::status::FulfillmentType;
use rust_decimal::Decimal;

use self::{
    receipt::{receipt, save_receipt},
    request::{
        AddPaymentRequest, CompleteRequest, CreateRequest, FULFILLMENT_TYPES, ItemInput,
        PreviewRequest, ReasonRequest, RefundRequest, UpdateRequest, check_items, check_payments,
        check_reason, items, payments,
    },
    response::{OrderResponse, PreviewResponse, responses},
};
use crate::{
    AppError, AppResult, AppState,
    access::{
        Can, OrdersCreate, OrdersDiscount, OrdersRefund, OrdersView, OrdersVoid, require,
        sees_costs,
    },
    envelope::{Pagination, Reply, success, success_with_pagination},
    extract::{AuthUser, JsonBody, Rule, Validator},
    params::{QueryParams, RawId, parse_id},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/orders", get(list).post(create))
        // Echo matches these against `/orders/:id`, where "preview" isn't a number.
        .route(
            "/api/v1/orders/preview",
            post(preview).get(preview_as_id).put(preview_as_id),
        )
        .route("/api/v1/orders/{id}", get(show).put(update))
        .route("/api/v1/orders/{id}/confirm", post(confirm))
        .route("/api/v1/orders/{id}/payments", post(add_payment))
        .route("/api/v1/orders/{id}/complete", post(complete))
        .route("/api/v1/orders/{id}/cancel", post(cancel))
        .route("/api/v1/orders/{id}/void", post(void))
        .route("/api/v1/orders/{id}/refund", post(refund))
        .route("/api/v1/orders/{id}/receipt", get(receipt))
}

/// The "not found" ones become "Order not found not found", as in Go (see
/// `branches::not_found`).
impl From<orders::Error> for AppError {
    fn from(err: orders::Error) -> Self {
        use orders::Error;
        match err {
            Error::NotFound
            | Error::CustomerNotFound
            | Error::VariantNotFound
            | Error::PaymentNotFound => Self::not_found(err.to_string()),
            Error::OutOfStock { .. } => Self::validation(err.to_string(), Vec::new()),
            Error::CustomerRequired
            | Error::NotDraft(_)
            | Error::Overpaid
            | Error::NotPayable
            | Error::NotConfirmed
            | Error::NotPaid
            | Error::NotCancellable
            | Error::AlreadyPaid
            | Error::NotVoidable
            | Error::PaymentOfAnotherOrder
            | Error::RefundTooLarge => Self::bad_request(err.to_string()),
            Error::Database(err) => err.into(),
        }
    }
}

async fn load(state: &AppState, user: &AuthUser, id: i64) -> AppResult<OrderResponse> {
    let order = db::get(&state.db, user.company_id, id)
        .await?
        .ok_or(orders::Error::NotFound)?;
    let costs = sees_costs(state, user).await?;
    responses(&state.db, user.company_id, vec![order], costs)
        .await?
        .pop()
        .ok_or_else(|| orders::Error::NotFound.into())
}

/// The order's id, if it was made at a branch the user works in.
async fn find(state: &AppState, user: &AuthUser, id: &str) -> AppResult<i64> {
    let id = parse_id(id, "order")?;
    if user.limited_to.is_some() {
        db::branch_of(&state.db, user.company_id, id)
            .await?
            .filter(|branch| user.works_in(*branch))
            .ok_or(orders::Error::NotFound)?;
    }
    Ok(id)
}

/// Taking an amount off a line needs a permission of its own.
async fn check_discounts(state: &AppState, user: &AuthUser, items: &[ItemInput]) -> AppResult<()> {
    if items.iter().any(|i| i.discount_amount > Decimal::ZERO) {
        require::<OrdersDiscount>(state, user).await?;
    }
    Ok(())
}

/// A fulfillment type that passed validation.
fn fulfillment_type(text: &str) -> AppResult<FulfillmentType> {
    text.parse()
        .map_err(|e| AppError::Internal(anyhow::Error::new(e)))
}

async fn list(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersView>,
    query: QueryParams,
) -> AppResult<Reply<Vec<OrderResponse>>> {
    let invalid = |_| AppError::bad_request("invalid query parameters");
    // Echo binds the whole query strictly here, unlike the other lists.
    let page = query.strict_int("page").map_err(invalid)?.unwrap_or(0);
    let per_page = query.strict_int("per_page").map_err(invalid)?.unwrap_or(0);
    let customer_id = query.strict_opt_int("customer_id").map_err(invalid)?;
    let page = page.max(1);
    let per_page = match per_page {
        n if n < 1 => 20,
        n => n.min(100),
    };
    let filter = ListFilter {
        search: query.get("search"),
        status: query.opt("status"),
        payment_status: query.opt("payment_status"),
        fulfillment_type: query.opt("fulfillment_type"),
        fulfillment_status: query.opt("fulfillment_status"),
        customer_id,
        date_from: query.opt("date_from"),
        date_to: query.opt("date_to"),
        branches: user.limited_to.as_deref(),
        limit: per_page,
        offset: (page - 1) * per_page,
    };
    let (rows, total) = db::list(&state.db, user.company_id, &filter).await?;
    let costs = sees_costs(&state, &user).await?;
    let data = responses(&state.db, user.company_id, rows, costs).await?;
    let pagination = Pagination::new(total, page, per_page, data.len() as i64);
    Ok(success_with_pagination(
        StatusCode::OK,
        "Orders retrieved successfully",
        data,
        pagination,
        None,
    ))
}

async fn show(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersView>,
    RawId(id): RawId,
) -> AppResult<Reply<OrderResponse>> {
    let id = find(&state, &user, &id).await?;
    let order = load(&state, &user, id).await?;
    Ok(success(
        StatusCode::OK,
        "Order retrieved successfully",
        order,
    ))
}

async fn preview_as_id(_: Can<OrdersView>) -> AppError {
    AppError::bad_request("invalid order ID")
}

async fn preview(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersCreate>,
    JsonBody(req): JsonBody<PreviewRequest>,
) -> AppResult<Reply<PreviewResponse>> {
    let mut v = Validator::new();
    v.list("items", req.items.as_ref().map(Vec::len));
    check_items(&mut v, req.items.as_deref().unwrap_or_default());
    v.finish()?;
    check_discounts(&state, &user, req.items.as_deref().unwrap_or_default()).await?;

    let items = items(req.items.as_deref().unwrap_or_default())?;
    let priced = orders::preview(
        &state.db,
        user.company_id,
        &items,
        req.promo_code.as_deref(),
    )
    .await?;
    Ok(success(
        StatusCode::OK,
        "Order preview calculated",
        priced.into(),
    ))
}

async fn create(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersCreate>,
    JsonBody(req): JsonBody<CreateRequest>,
) -> AppResult<Reply<OrderResponse>> {
    let kind = req.fulfillment_type.as_deref().filter(|k| !k.is_empty());
    let mut v = Validator::new();
    v.optional("fulfillment_type", kind, &[Rule::OneOf(FULFILLMENT_TYPES)])
        .list("items", req.items.as_ref().map(Vec::len));
    check_items(&mut v, req.items.as_deref().unwrap_or_default());
    v.finish()?;
    check_discounts(&state, &user, req.items.as_deref().unwrap_or_default()).await?;

    let order = NewOrder {
        customer_id: req.customer_id,
        fulfillment_type: kind.map_or(Ok(FulfillmentType::Counter), fulfillment_type)?,
        shipping_address: req.shipping_address.as_deref(),
        items: &items(req.items.as_deref().unwrap_or_default())?,
        payments: &payments(req.payments.as_deref().unwrap_or_default()),
        notes: req.notes.as_deref(),
        offline_id: req.offline_id.as_deref(),
        promo_code: req.promo_code.as_deref(),
    };
    let id = orders::create(&state.db, user.actor()?, &order).await?;
    Ok(success(
        StatusCode::CREATED,
        "Order created successfully",
        load(&state, &user, id).await?,
    ))
}

async fn update(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersCreate>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<UpdateRequest>,
) -> AppResult<Reply<OrderResponse>> {
    let id = find(&state, &user, &id).await?;
    let kind = req.fulfillment_type.as_deref();
    let mut v = Validator::new();
    v.optional("fulfillment_type", kind, &[Rule::OneOf(FULFILLMENT_TYPES)]);
    if let Some(items) = &req.items {
        v.list("items", Some(items.len()));
        check_items(&mut v, items);
    }
    v.finish()?;
    check_discounts(&state, &user, req.items.as_deref().unwrap_or_default()).await?;

    let changes = OrderChanges {
        customer_id: req.customer_id,
        fulfillment_type: kind.map(fulfillment_type).transpose()?,
        items: &items(req.items.as_deref().unwrap_or_default())?,
        shipping_address: req.shipping_address,
        notes: req.notes,
    };
    orders::update(&state.db, user.company_id, id, changes).await?;
    Ok(success(
        StatusCode::OK,
        "Order updated successfully",
        load(&state, &user, id).await?,
    ))
}

async fn confirm(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersCreate>,
    RawId(id): RawId,
) -> AppResult<Reply<OrderResponse>> {
    let id = find(&state, &user, &id).await?;
    orders::confirm(&state.db, user.company_id, id).await?;
    Ok(success(
        StatusCode::OK,
        "Order confirmed successfully",
        load(&state, &user, id).await?,
    ))
}

async fn add_payment(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersCreate>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<AddPaymentRequest>,
) -> AppResult<Reply<OrderResponse>> {
    let id = find(&state, &user, &id).await?;
    let mut v = Validator::new();
    v.list("payments", req.payments.as_ref().map(Vec::len));
    check_payments(&mut v, req.payments.as_deref().unwrap_or_default());
    v.finish()?;

    let payments = payments(req.payments.as_deref().unwrap_or_default());
    orders::add_payments(&state.db, (&user).into(), id, &payments).await?;
    Ok(success(
        StatusCode::OK,
        "Payment added successfully",
        load(&state, &user, id).await?,
    ))
}

async fn complete(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersCreate>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<CompleteRequest>,
) -> AppResult<Reply<OrderResponse>> {
    let id = find(&state, &user, &id).await?;
    orders::complete(&state.db, user.company_id, id, req.fulfillment_status()?).await?;

    let order = load(&state, &user, id).await?;
    // Best-effort, like Go: the sale stands even if the snapshot fails.
    if let Err(err) = save_receipt(&state.db, user.company_id, &order).await {
        tracing::error!(order_id = id, error = ?err, "failed to save receipt snapshot");
    }
    Ok(success(
        StatusCode::OK,
        "Order completed successfully",
        order,
    ))
}

async fn cancel(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersVoid>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<ReasonRequest>,
) -> AppResult<Reply<OrderResponse>> {
    let id = find(&state, &user, &id).await?;
    orders::cancel(&state.db, user.company_id, id, check_reason(&req)?).await?;
    Ok(success(
        StatusCode::OK,
        "Order cancelled successfully",
        load(&state, &user, id).await?,
    ))
}

async fn void(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersVoid>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<ReasonRequest>,
) -> AppResult<Reply<OrderResponse>> {
    let id = find(&state, &user, &id).await?;
    orders::void(&state.db, (&user).into(), id, check_reason(&req)?).await?;
    Ok(success(
        StatusCode::OK,
        "Order voided successfully",
        load(&state, &user, id).await?,
    ))
}

async fn refund(
    State(state): State<AppState>,
    Can(user, _): Can<OrdersRefund>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<RefundRequest>,
) -> AppResult<Reply<OrderResponse>> {
    let id = find(&state, &user, &id).await?;
    let refund = Refund {
        payment_id: req.payment_id.unwrap_or(0),
        amount: req.amount,
        reason: req.refund_reason.as_deref().unwrap_or_default(),
    };
    Validator::new()
        .int("payment_id", refund.payment_id, &[Rule::Required])
        .decimal("amount", refund.amount, &[Rule::Required, Rule::Positive])
        .field("refund_reason", refund.reason, &[Rule::Required])
        .finish()?;

    orders::refund(&state.db, (&user).into(), id, &refund).await?;
    Ok(success(
        StatusCode::OK,
        "Payment refunded successfully",
        load(&state, &user, id).await?,
    ))
}
