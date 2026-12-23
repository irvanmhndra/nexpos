//! Which branch a request works in. Needs `DATABASE_URL` (see `common`).

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use shop::{call, call_at, first_branch, new_shop, sale, stocked_product};

mod common;
mod shop;

async fn branch_of_order(db: &PgPool, body: &Value) -> i64 {
    sqlx::query_scalar("SELECT branch_id FROM orders WHERE id = $1")
        .bind(body["data"]["id"].as_i64().unwrap())
        .fetch_one(db)
        .await
        .unwrap()
}

async fn work_in_the_picked_branch(db: PgPool) {
    let (app, other) = new_shop(db.clone(), "lain").await;
    let foreign = first_branch(&app, &other).await;
    let (app, token) = new_shop(db.clone(), "toko").await;
    let main = first_branch(&app, &token).await;
    let branch = json!({"code": "B2", "name": "Cabang Dua", "is_active": true});
    let (_, body) = call(&app, Method::POST, "/api/v1/branches", &token, branch).await;
    let second = body["data"]["id"].as_i64().unwrap();
    let variant = stocked_product(&app, &token, &[main, second]).await;

    let orders = "/api/v1/orders";
    let (status, body) = call(&app, Method::POST, orders, &token, sale(variant)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(branch_of_order(&db, &body).await, main, "none picked");

    let at_second = Some(second);
    let (status, body) =
        call_at(&app, Method::POST, orders, &token, at_second, sale(variant)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(branch_of_order(&db, &body).await, second, "the picked one");

    let shift = json!({"branch_id": second, "opening_float": 0});
    let (status, body) = call(&app, Method::POST, "/api/v1/shifts", &token, shift).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let current = "/api/v1/shifts/current";
    let (status, _) = call_at(&app, Method::GET, current, &token, at_second, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "the shift at the picked branch");

    let (status, body) = call_at(
        &app,
        Method::POST,
        orders,
        &token,
        Some(foreign),
        sale(variant),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "another shop's: {body}");
}

/// Staff accounts have no branch of their own.
async fn staff_sell_in_their_own_shop(db: PgPool) {
    let (_, _) = new_shop(db.clone(), "lain").await;
    let (app, token) = new_shop(db.clone(), "toko").await;
    let main = first_branch(&app, &token).await;
    let variant = stocked_product(&app, &token, &[main]).await;
    let staff: i64 = sqlx::query_scalar("SELECT id FROM roles WHERE code = 'staff'")
        .fetch_one(&db)
        .await
        .unwrap();
    let kasir = json!({"name": "Kasir", "email": "kasir@toko.test", "password": "staff-password", "role_id": staff});
    let (status, body) = call(&app, Method::POST, "/api/v1/users", &token, kasir).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let login = json!({"email": "kasir@toko.test", "password": "staff-password"});
    let (_, body) = call(&app, Method::POST, "/api/v1/auth/login", "", login).await;
    let kasir = body["data"]["access_token"].as_str().unwrap();

    let (status, body) = call(&app, Method::POST, "/api/v1/orders", kasir, sale(variant)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(branch_of_order(&db, &body).await, main);
}

#[tokio::test]
async fn requests_work_in_the_picked_branch() {
    common::with_database("nexpos_branch_it", work_in_the_picked_branch).await;
}

#[tokio::test]
async fn staff_without_a_branch_can_sell() {
    common::with_database("nexpos_staff_it", staff_sell_in_their_own_shop).await;
}
