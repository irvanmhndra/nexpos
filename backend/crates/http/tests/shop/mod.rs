//! A freshly registered shop and requests to it.
#![allow(dead_code, reason = "each test binary uses some of these")]

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use nexpos_http::AppState;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub async fn call(
    app: &Router,
    method: Method,
    path: &str,
    token: &str,
    body: Value,
) -> (StatusCode, Value) {
    call_at(app, method, path, token, None, body).await
}

/// `call` with the branch picked in the header of the web app.
pub async fn call_at(
    app: &Router,
    method: Method,
    path: &str,
    token: &str,
    branch: Option<i64>,
    body: Value,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("x-real-ip", "10.0.0.1")
        .header(header::CONTENT_TYPE, "application/json");
    if !token.is_empty() {
        req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(branch) = branch {
        req = req.header("x-branch-id", branch);
    }
    let req = req.body(Body::from(body.to_string())).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// A new shop's app and its owner's token.
pub async fn new_shop(db: PgPool, name: &str) -> (Router, String) {
    let app = nexpos_http::app(AppState::new(db));
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        "",
        json!({
            "name": format!("Owner {name}"), "email": format!("owner@{name}.test"),
            "password": "tenant-password",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let token = body["data"]["access_token"].as_str().unwrap().to_owned();
    (app, token)
}

/// A product with 10 in stock at each of `branches`. Returns the variant.
pub async fn stocked_product(app: &Router, token: &str, branches: &[i64]) -> i64 {
    let product =
        json!({"name": "Kopi", "variants": [{"sku": "KS-1", "name": "Default", "price": 18000}]});
    let (status, body) = call(app, Method::POST, "/api/v1/products", token, product).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let variant = body["data"]["variants"][0]["id"].as_i64().unwrap();
    for branch in branches {
        let stock =
            json!({"variant_id": variant, "branch_id": branch, "type": "IN", "quantity": 10});
        let (status, body) =
            call(app, Method::POST, "/api/v1/inventory/adjust", token, stock).await;
        assert!(status.is_success(), "{body}");
    }
    variant
}

pub fn sale(variant: i64) -> Value {
    json!({
        "fulfillment_type": "counter",
        "items": [{"product_variant_id": variant, "quantity": 1}],
        "payments": [{"method": "cash", "amount": 18000}],
    })
}

pub async fn first_branch(app: &Router, token: &str) -> i64 {
    let (_, body) = call(app, Method::GET, "/api/v1/branches", token, Value::Null).await;
    body["data"][0]["id"].as_i64().unwrap()
}

/// Of everyone hired through `hire`.
pub const PASSWORD: &str = "staff-password";

pub async fn role(app: &Router, token: &str, code: &str) -> i64 {
    let (status, body) = call(app, Method::GET, "/api/v1/roles", token, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let roles = body["data"].as_array().unwrap();
    roles.iter().find(|r| r["code"] == code).unwrap()["id"]
        .as_i64()
        .unwrap()
}

/// Adds a user through the API. Returns their id.
pub async fn hire(app: &Router, token: &str, email: &str, code: &str) -> i64 {
    let role = role(app, token, code).await;
    let user = json!({"name": "Karyawan", "email": email, "password": PASSWORD, "role_id": role});
    let (status, body) = call(app, Method::POST, "/api/v1/users", token, user).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(
        body["data"]["role_id"], role,
        "the role sent is the role given"
    );
    body["data"]["id"].as_i64().unwrap()
}

pub async fn sign_in(app: &Router, email: &str) -> String {
    let login = json!({"email": email, "password": PASSWORD});
    let (status, body) = call(app, Method::POST, "/api/v1/auth/login", "", login).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["data"]["access_token"].as_str().unwrap().to_owned()
}
