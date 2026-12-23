//! `/api/v1/users`: the people who work in the company, and the roles they can have.
//!
//! An update's response shows the `updated_at` from before the update, as Go's did.

use axum::{
    Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch},
};
use chrono::{DateTime, Utc};
use nexpos_app::users::{self as app, NewUser, UserChanges};
use nexpos_db::{
    CompanyId, access,
    users::{self as db, ListFilter, UserRow},
};
use serde::{Deserialize, Serialize};

use crate::{
    AppError, AppResult, AppState,
    access::{Can, UsersCreate, UsersDelete, UsersUpdate, UsersView, require},
    auth::hash_password,
    envelope::{Pagination, Reply, success, success_message, success_with_pagination},
    extract::{AuthUser, JsonBody, Rule, Validator},
    params::{QueryParams, RawId, parse_id},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/users", get(list).post(create))
        .route("/api/v1/users/{id}", get(show).put(update).delete(destroy))
        .route("/api/v1/users/{id}/status", patch(update_status))
        .route("/api/v1/roles", get(roles))
}

const DEFAULT_LIMIT: i64 = 10;
const MAX_LIMIT: i64 = 100;

#[derive(Default, Deserialize)]
#[serde(default)]
struct CreateRequest {
    email: Option<String>,
    password: Option<String>,
    name: Option<String>,
    /// Staff when left out.
    role_id: Option<i64>,
    /// Where they work, the first being where they start. Empty for everywhere.
    branch_ids: Option<Vec<i64>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct UpdateRequest {
    email: Option<String>,
    name: Option<String>,
    role_id: Option<i64>,
    branch_ids: Option<Vec<i64>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StatusRequest {
    status: Option<String>,
}

#[derive(Serialize)]
struct UserResponse {
    id: i64,
    company_id: CompanyId,
    role_id: Option<i64>,
    email: String,
    name: String,
    status: String,
    all_branches: bool,
    /// Empty for someone who works in all branches.
    branch_ids: Vec<i64>,
    #[serde(serialize_with = "crate::time::serialize")]
    created_at: DateTime<Utc>,
    #[serde(serialize_with = "crate::time::serialize")]
    updated_at: DateTime<Utc>,
}

impl From<UserRow> for UserResponse {
    fn from(u: UserRow) -> Self {
        Self {
            id: u.id,
            company_id: u.company_id,
            role_id: u.role_id,
            email: u.email,
            name: u.name,
            status: u.status,
            all_branches: u.all_branches,
            branch_ids: u.branch_ids,
            created_at: u.created_at,
            updated_at: u.updated_at,
        }
    }
}

#[derive(Serialize)]
struct RoleResponse {
    id: i64,
    code: String,
    name: String,
    is_system: bool,
}

impl From<access::Role> for RoleResponse {
    fn from(r: access::Role) -> Self {
        Self {
            id: r.id,
            code: r.code,
            name: r.name,
            is_system: r.is_system,
        }
    }
}

impl From<app::Error> for AppError {
    fn from(err: app::Error) -> Self {
        use app::Error;
        match err {
            Error::NotFound => Self::not_found(err.to_string()),
            Error::RoleNotFound | Error::LastOwner | Error::HasHistory => {
                Self::bad_request(err.to_string())
            }
            Error::AssignOwner | Error::ChangeOwner => Self::Forbidden(err.to_string()),
            Error::Branch(err) => Self::bad_request(err.to_string()),
            Error::EmailTaken => Self::email_already_exists(),
            Error::Database(err) => err.into(),
        }
    }
}

fn parse_user_id(raw: &str) -> AppResult<i64> {
    // The only resource whose message says "id" in lowercase.
    raw.parse()
        .map_err(|_| AppError::bad_request("invalid user id"))
}

async fn list(
    State(state): State<AppState>,
    Can(user, _): Can<UsersView>,
    query: QueryParams,
) -> AppResult<Reply<Vec<UserResponse>>> {
    let invalid = |_| AppError::bad_request("invalid query params");
    let page = query
        .strict_int("page")
        .map_err(invalid)?
        .filter(|p| *p >= 1)
        .unwrap_or(1);
    let limit = query
        .strict_int("limit")
        .map_err(invalid)?
        .filter(|l| (1..=MAX_LIMIT).contains(l))
        .unwrap_or(DEFAULT_LIMIT);

    let filter = ListFilter {
        search: query.get("search"),
        status: query.get("status"),
        limit,
        offset: (page - 1) * limit,
    };
    let (rows, total) = db::list(&state.db, user.company_id, &filter).await?;
    let pagination = Pagination::new(total, page, limit, rows.len() as i64);
    let data = rows.into_iter().map(UserResponse::from).collect();
    Ok(success_with_pagination(
        StatusCode::OK,
        "User list retrieved",
        data,
        pagination,
        None,
    ))
}

async fn create(
    State(state): State<AppState>,
    Can(user, _): Can<UsersCreate>,
    JsonBody(req): JsonBody<CreateRequest>,
) -> AppResult<Reply<UserResponse>> {
    let email = req.email.unwrap_or_default();
    let password = req.password.unwrap_or_default();
    let name = req.name.unwrap_or_default();
    Validator::new()
        .field("email", &email, &[Rule::Required, Rule::Email])
        .field("password", &password, &[Rule::Required, Rule::Min(8)])
        .field(
            "name",
            &name,
            &[Rule::Required, Rule::Min(2), Rule::Max(100)],
        )
        .finish()?;

    let password_hash = hash_password(password).await?;
    let new = NewUser {
        role_id: req.role_id,
        email: &email,
        password_hash: &password_hash,
        name: &name,
        branch_ids: req.branch_ids.as_deref().unwrap_or_default(),
    };
    let row = app::create(&state.db, (&user).into(), &new).await?;
    Ok(success(
        StatusCode::CREATED,
        "User created successfully",
        row.into(),
    ))
}

async fn show(
    State(state): State<AppState>,
    Can(user, _): Can<UsersView>,
    RawId(id): RawId,
) -> AppResult<Reply<UserResponse>> {
    let id = parse_user_id(&id)?;
    let row = db::get(&state.db, user.company_id, id)
        .await?
        .ok_or(app::Error::NotFound)?;
    Ok(success(
        StatusCode::OK,
        "User retrieved successfully",
        row.into(),
    ))
}

/// Everyone may change their own name and email; the rest takes `users.update`.
async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    RawId(id): RawId,
    body: Result<JsonBody<UpdateRequest>, AppError>,
) -> AppResult<Reply<UserResponse>> {
    let own_profile = id.parse() == Ok(user.user_id)
        && matches!(&body, Ok(JsonBody(b)) if b.role_id.is_none() && b.branch_ids.is_none());
    if !own_profile {
        require::<UsersUpdate>(&state, &user).await?;
    }
    let id = parse_user_id(&id)?;
    let JsonBody(req) = body?;
    // Empty means "leave it".
    let email = req.email.as_deref().filter(|e| !e.is_empty());
    let name = req.name.as_deref().filter(|n| !n.is_empty());
    Validator::new()
        .optional("email", email, &[Rule::Email])
        .optional("name", name, &[Rule::Min(2), Rule::Max(100)])
        .finish()?;

    let changes = UserChanges {
        role_id: req.role_id,
        email,
        name,
        branch_ids: req.branch_ids.as_deref(),
    };
    let row = app::update(&state.db, (&user).into(), id, &changes).await?;
    Ok(success(
        StatusCode::OK,
        "User updated successfully",
        row.into(),
    ))
}

async fn update_status(
    State(state): State<AppState>,
    Can(user, _): Can<UsersUpdate>,
    RawId(id): RawId,
    JsonBody(req): JsonBody<StatusRequest>,
) -> AppResult<Reply<()>> {
    let id = parse_user_id(&id)?;
    let status = req.status.unwrap_or_default();
    Validator::new()
        .field(
            "status",
            &status,
            &[Rule::Required, Rule::OneOf("active inactive")],
        )
        .finish()?;
    app::set_active(&state.db, (&user).into(), id, status == "active").await?;
    Ok(success_message(
        StatusCode::OK,
        "User status updated successfully",
    ))
}

async fn destroy(
    State(state): State<AppState>,
    Can(user, _): Can<UsersDelete>,
    RawId(id): RawId,
) -> AppResult<Reply<()>> {
    let id = parse_id(&id, "user").map_err(|_| AppError::bad_request("invalid user id"))?;
    app::delete(&state.db, (&user).into(), id).await?;
    Ok(success_message(StatusCode::OK, "User deleted successfully"))
}

/// The roles the user form picks from.
async fn roles(
    State(state): State<AppState>,
    Can(user, _): Can<UsersView>,
) -> AppResult<Reply<Vec<RoleResponse>>> {
    let roles = access::assignable_roles(&state.db, user.company_id).await?;
    let data = roles.into_iter().map(RoleResponse::from).collect();
    Ok(success(StatusCode::OK, "Roles retrieved", data))
}
