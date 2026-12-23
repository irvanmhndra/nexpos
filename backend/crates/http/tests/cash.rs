//! What the drawer should hold: shifts and the daily settlement count the cash
//! that stayed, not what customers handed over.

mod common;
mod shop;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::{Value, json};
use shop::call;
use sqlx::PgPool;

async fn post(app: &Router, path: &str, token: &str, body: Value) -> Value {
    let (status, body) = call(app, Method::POST, path, token, body).await;
    assert!(status.is_success(), "{path}: {body}");
    body["data"].clone()
}

async fn open_shift(app: &Router, token: &str, branch: i64) -> i64 {
    let shift = json!({"branch_id": branch, "opening_float": 100_000});
    let shift = post(app, "/api/v1/shifts", token, shift).await;
    shift["id"].as_i64().unwrap()
}

/// What the closed shift says the drawer should hold.
async fn close_shift(app: &Router, token: &str, shift: i64) -> Value {
    let path = format!("/api/v1/shifts/{shift}/close");
    let closed = post(app, &path, token, json!({"actual_cash": 0})).await;
    closed["expected_cash"].clone()
}

/// A sale of Rp 18.000 paid with a Rp 50.000 note.
async fn sale_with_change(app: &Router, token: &str, variant: i64) -> Value {
    let mut sale = shop::sale(variant);
    sale["payments"][0]["amount"] = json!(50_000);
    post(app, "/api/v1/orders", token, sale).await
}

async fn change_scenario(db: PgPool) {
    let (app, token) = shop::new_shop(db, "toko").await;
    let (app, token) = (&app, token.as_str());
    let branch = shop::first_branch(app, token).await;
    let variant = shop::stocked_product(app, token, &[branch]).await;
    let shift = open_shift(app, token, branch).await;

    let order = sale_with_change(app, token, variant).await;
    assert_eq!(order["paid_amount"], 18_000, "{order}");
    assert_eq!(order["payments"][0]["amount"], 18_000, "{order}");
    assert_eq!(order["payments"][0]["change_amount"], 32_000, "{order}");
    let current = || {
        call(
            app,
            Method::GET,
            "/api/v1/shifts/current",
            token,
            Value::Null,
        )
    };
    let open = current().await.1["data"].clone();
    assert_eq!(open["expected_cash"], 118_000, "{open}");
    assert_eq!(open["cashier_name"], "Owner toko", "{open}");
    assert_eq!(close_shift(app, token, shift).await, 118_000);
    let (status, body) = current().await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], Value::Null, "{body}");

    // Only cash can be given back as change.
    let mut sale = shop::sale(variant);
    sale["payments"] = json!([{"method": "qris", "amount": 50_000}]);
    let (status, body) = call(app, Method::POST, "/api/v1/orders", token, sale).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    // A split payment: the change comes out of the cash.
    let mut sale = shop::sale(variant);
    sale["payments"] =
        json!([{"method": "cash", "amount": 20_000}, {"method": "qris", "amount": 10_000}]);
    let order = post(app, "/api/v1/orders", token, sale).await;
    assert_eq!(order["payments"][0]["amount"], 8_000, "{order}");
    assert_eq!(order["payments"][1]["amount"], 10_000, "{order}");
}

#[tokio::test]
async fn change_is_not_in_the_drawer() {
    common::with_database("nexpos_cash_change_it", change_scenario).await;
}

async fn void_scenario(db: PgPool) {
    let (app, token) = shop::new_shop(db.clone(), "toko").await;
    let (app, token) = (&app, token.as_str());
    let branch = shop::first_branch(app, token).await;
    let variant = shop::stocked_product(app, token, &[branch]).await;
    let void = async |order: &Value| {
        let path = format!("/api/v1/orders/{}/void", order["id"]);
        post(app, &path, token, json!({"reason": "Salah input"})).await
    };

    let shift = open_shift(app, token, branch).await;
    let voided = void(&sale_with_change(app, token, variant).await).await;
    assert_eq!(voided["refunded_total"], 18_000, "{voided}");
    assert_eq!(voided["balance_due"], 0, "{voided}");
    let earlier = sale_with_change(app, token, variant).await;
    assert_eq!(close_shift(app, token, shift).await, 118_000);

    // Money given back in the next shift leaves that shift's drawer.
    let shift = open_shift(app, token, branch).await;
    void(&earlier).await;
    assert_eq!(close_shift(app, token, shift).await, 82_000);
}

#[tokio::test]
async fn a_voided_sale_gives_the_money_back() {
    common::with_database("nexpos_cash_void_it", void_scenario).await;
}

async fn two_drawers_scenario(db: PgPool) {
    let (app, owner) = shop::new_shop(db, "toko").await;
    let (app, owner) = (&app, owner.as_str());
    let branch = shop::first_branch(app, owner).await;
    let variant = shop::stocked_product(app, owner, &[branch]).await;
    shop::hire(app, owner, "sari@toko.test", "staff").await;
    shop::hire(app, owner, "budi@toko.test", "staff").await;
    let sari = &shop::sign_in(app, "sari@toko.test").await;
    let budi = &shop::sign_in(app, "budi@toko.test").await;
    let sell = async |token: &str| post(app, "/api/v1/orders", token, shop::sale(variant)).await;

    // Alone at the branch, Sari's drawer also takes what the owner sells.
    let sari_shift = open_shift(app, sari, branch).await;
    sell(owner).await;
    // With two drawers open, each holds its own cashier's sales.
    let budi_shift = open_shift(app, budi, branch).await;
    let sale = sell(sari).await;
    sell(sari).await;
    sell(budi).await;
    // The owner has no drawer: the money goes back out of the one it went into.
    let path = format!("/api/v1/orders/{}/void", sale["id"]);
    post(app, &path, owner, json!({"reason": "Salah input"})).await;

    assert_eq!(close_shift(app, sari, sari_shift).await, 136_000);
    assert_eq!(close_shift(app, budi, budi_shift).await, 118_000);
    let again = format!("/api/v1/shifts/{budi_shift}/close");
    let (status, _) = call(app, Method::POST, &again, budi, json!({"actual_cash": 0})).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a closed shift stays closed"
    );
}

#[tokio::test]
async fn each_drawer_holds_its_own_cash() {
    common::with_database("nexpos_cash_two_it", two_drawers_scenario).await;
}
