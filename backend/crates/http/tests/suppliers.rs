//! Supplier endpoints against a real database. Needs `DATABASE_URL` (see `common`).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use shop::{call, new_shop};

mod common;
mod shop;

/// The form doesn't ask whether a supplier is active, so leaving it out must
/// not hide the supplier from purchase orders.
async fn active_unless_said_otherwise(db: PgPool) {
    let (app, token) = new_shop(db, "toko").await;
    let token = &token;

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

async fn purchase_orders_name_the_supplier(db: PgPool) {
    let (app, token) = new_shop(db.clone(), "toko").await;
    let supplier = json!({"name": "PT Sumber", "code": "SUP001", "phone": "0812"});
    let (_, body) = call(&app, Method::POST, "/api/v1/suppliers", &token, supplier).await;
    let supplier_id = body["data"]["id"].as_i64().unwrap();
    let branch_id: i64 = sqlx::query_scalar("SELECT id FROM branches")
        .fetch_one(&db)
        .await
        .unwrap();
    let order = json!({
        "branch_id": branch_id, "supplier_id": supplier_id,
        "items": [{"sku": "KS-1", "variant_name": "Kopi Susu", "quantity": 5, "unit_cost": 8000}],
    });
    let (status, body) = call(&app, Method::POST, "/api/v1/purchase-orders", &token, order).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    // The web app offers to receive an order once it is placed.
    assert_eq!(body["data"]["status"], "ordered", "{body}");
    let path = format!("/api/v1/purchase-orders/{}", body["data"]["id"]);

    let (_, body) = call(&app, Method::GET, &path, &token, Value::Null).await;
    assert_eq!(body["data"]["supplier"]["name"], "PT Sumber", "{body}");
    assert_eq!(body["data"]["supplier"]["phone"], "0812");
    let (_, body) = call(
        &app,
        Method::GET,
        "/api/v1/purchase-orders",
        &token,
        Value::Null,
    )
    .await;
    assert_eq!(body["data"][0]["supplier"]["name"], "PT Sumber", "{body}");
}

#[tokio::test]
async fn a_purchase_order_names_its_supplier() {
    common::with_database("nexpos_po_supplier_it", purchase_orders_name_the_supplier).await;
}
