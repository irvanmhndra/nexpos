//! Supplier endpoints against a real database. Needs `DATABASE_URL` (see `common`).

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

mod common;

async fn call(
    app: &Router,
    method: Method,
    path: &str,
    token: &str,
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
    let req = req.body(Body::from(body.to_string())).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// The form doesn't ask whether a supplier is active, so leaving it out must
/// not hide the supplier from purchase orders.
async fn active_unless_said_otherwise(db: PgPool) {
    let app = nexpos_http::app(AppState::new(db));
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        "",
        json!({
            "company_name": "Toko", "company_code": "TOKO", "name": "Owner",
            "email": "owner@toko.test", "password": "tenant-password",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let token = body["data"]["access_token"].as_str().unwrap();

    let supplier = json!({"name": "PT Sumber", "code": "SUP001"});
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/v1/suppliers",
        token,
        supplier.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["is_active"], true, "a new supplier");
    let path = format!("/api/v1/suppliers/{}", body["data"]["id"]);

    let (_, body) = call(&app, Method::PUT, &path, token, supplier.clone()).await;
    assert_eq!(body["data"]["is_active"], true, "an edit keeps it active");

    let mut off = supplier.clone();
    off["is_active"] = json!(false);
    let (_, body) = call(&app, Method::PUT, &path, token, off).await;
    assert_eq!(body["data"]["is_active"], false, "switched off");

    let (_, body) = call(&app, Method::PUT, &path, token, supplier).await;
    assert_eq!(body["data"]["is_active"], false, "an edit keeps it off");
}

#[tokio::test]
async fn a_supplier_is_active_unless_said_otherwise() {
    common::with_database("nexpos_suppliers_it", active_unless_said_otherwise).await;
}
