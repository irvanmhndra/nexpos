//! Order endpoints against a real database. Needs `DATABASE_URL` (see `common`).

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use nexpos_http::AppState;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

mod common;
mod shop;

async fn post(app: &Router, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
    let mut req = Request::post(path)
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

async fn fulfillment_status_scenario(db: PgPool) {
    let app = nexpos_http::app(AppState::new(db.clone()));
    let (status, body) = post(
        &app,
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

    // A paid delivery, ready to be completed.
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO orders (company_id, branch_id, order_no, cashier_id, status, payment_status, \
             fulfillment_type, fulfillment_status, shipping_address) \
         SELECT u.company_id, b.id, 'ORD-1', u.id, 'confirmed', 'paid', 'delivery', 'pending', 'Jl. A' \
         FROM users u JOIN branches b ON b.company_id = u.company_id RETURNING id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let path = format!("/api/v1/orders/{id}/complete");

    for wrong in ["teleported", ""] {
        let (status, body) = post(&app, &path, token, json!({ "fulfillment_status": wrong })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["errors"][0]["field"], "fulfillment_status", "{body}");
    }
    let (status, body) = post(
        &app,
        &path,
        token,
        json!({ "fulfillment_status": "delivered" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["fulfillment_status"], "delivered");
}

#[tokio::test]
async fn an_unknown_fulfillment_status_is_a_field_error() {
    common::with_database("nexpos_orders_it", fulfillment_status_scenario).await;
}

/// Two cashiers taking payment in the same moment.
async fn sales_at_the_same_moment(db: PgPool) {
    let (app, token) = shop::new_shop(db, "toko").await;
    let branch = shop::first_branch(&app, &token).await;
    let variant = shop::stocked_product(&app, &token, &[branch]).await;
    let mut sales = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let (app, token) = (app.clone(), token.clone());
        sales.spawn(async move { post(&app, "/api/v1/orders", &token, shop::sale(variant)).await });
    }
    for (status, body) in sales.join_all().await {
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
}

#[tokio::test]
async fn every_sale_gets_its_own_number() {
    common::with_database("nexpos_order_no_it", sales_at_the_same_moment).await;
}
