//! What narrows a role further: the branches someone works in, what things cost,
//! discounts, and promotions that must be asked for.

mod common;
mod shop;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::{Value, json};
use shop::{call, call_at, first_branch, hire, new_shop, sale, sign_in, stocked_product};
use sqlx::PgPool;

async fn get(app: &Router, token: &str, path: &str) -> (StatusCode, Value) {
    call(app, Method::GET, path, token, Value::Null).await
}

async fn new_branch(app: &Router, token: &str, code: &str) -> i64 {
    let branch = json!({"code": code, "name": code, "is_active": true});
    let (status, body) = call(app, Method::POST, "/api/v1/branches", token, branch).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["data"]["id"].as_i64().unwrap()
}

async fn branches_scenario(db: PgPool) {
    let (app, owner) = new_shop(db.clone(), "toko").await;
    let (other_app, other) = new_shop(db, "lain").await;
    let pusat = first_branch(&app, &owner).await;
    let kemang = new_branch(&app, &owner, "KMG").await;
    let foreign = first_branch(&other_app, &other).await;
    let variant = stocked_product(&app, &owner, &[pusat, kemang]).await;
    let kasir = hire(&app, &owner, "kasir@toko.test", "staff").await;
    let staff = sign_in(&app, "kasir@toko.test").await;
    let kasir = format!("/api/v1/users/{kasir}");
    let at = async |token: &str, branch: i64, method: Method, path: &str, body: Value| {
        call_at(&app, method, path, token, Some(branch), body).await
    };

    // Everywhere until told otherwise.
    let (_, body) = get(&app, &owner, &kasir).await;
    assert_eq!(body["data"]["all_branches"], true, "{body}");
    assert_eq!(body["data"]["branch_ids"], json!([]), "{body}");
    let (status, body) = at(&staff, pusat, Method::POST, "/api/v1/orders", sale(variant)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let at_pusat = body["data"]["id"].as_i64().unwrap();

    // Another company's branch can't be given, nor can staff widen their own.
    let give = |ids: Value| json!({"branch_ids": ids});
    let (status, _) = call(&app, Method::PUT, &kasir, &owner, give(json!([foreign]))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = call(&app, Method::PUT, &kasir, &owner, give(json!([kemang]))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["all_branches"], false, "{body}");
    let (_, body) = get(&app, &owner, &kasir).await;
    assert_eq!(body["data"]["branch_ids"], json!([kemang]), "{body}");
    let (status, _) = call(&app, Method::PUT, &kasir, &staff, give(json!([]))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // From the next request on they see and sell only there.
    let (_, body) = get(&app, &staff, "/api/v1/branches").await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1, "{body}");
    assert_eq!(body["data"][0]["id"], kemang);
    let (status, body) = at(&staff, pusat, Method::POST, "/api/v1/orders", sale(variant)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error_code"], "BRANCH_NOT_ALLOWED");
    let (status, body) = call(&app, Method::POST, "/api/v1/orders", &staff, sale(variant)).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "their branch without naming it: {body}"
    );
    let own = body["data"]["id"].clone();

    let (_, body) = get(&app, &staff, "/api/v1/orders").await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1, "{body}");
    assert_eq!(body["data"][0]["id"], own);
    assert_eq!(body["meta"]["pagination"]["total_records"], 1);
    let order = format!("/api/v1/orders/{at_pusat}");
    for (method, path, body) in [
        (Method::GET, order.clone(), Value::Null),
        (Method::GET, format!("{order}/receipt"), Value::Null),
        (Method::PUT, order.clone(), json!({"notes": "x"})),
        (Method::POST, format!("{order}/confirm"), json!({})),
        (Method::POST, format!("{order}/complete"), json!({})),
        (
            Method::POST,
            format!("{order}/payments"),
            json!({"payments": [{"method": "cash", "amount": 1}]}),
        ),
    ] {
        let (status, body) = call(&app, method, &path, &staff, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
    }
    for path in [
        "inventory",
        "inventory/stats",
        "inventory/movements",
        "inventory/movements/stats",
    ] {
        let (status, _) = get(&app, &staff, &format!("/api/v1/{path}?branch_id={pusat}")).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
        let (status, _) = get(&app, &staff, &format!("/api/v1/{path}?branch_id={kemang}")).await;
        assert_eq!(status, StatusCode::OK, "{path}");
    }
    let (_, body) = get(&app, &staff, "/api/v1/inventory/movements").await;
    let moved = body["data"].as_array().unwrap();
    assert!(
        !moved.is_empty() && moved.iter().all(|m| m["branch_id"] == kemang),
        "{body}"
    );
    let (status, _) = get(&app, &staff, &format!("/api/v1/branches/{pusat}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let shift = json!({"branch_id": pusat, "opening_float": 0});
    let (status, _) = call(&app, Method::POST, "/api/v1/shifts", &staff, shift).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Someone who manages branches works in all of them, whatever is ticked.
    let role = shop::role(&app, &owner, "admin").await;
    let (status, _) = call(&app, Method::PUT, &kasir, &owner, json!({"role_id": role})).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = get(&app, &staff, &order).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn staff_work_only_at_their_branches() {
    common::with_database("nexpos_limit_branch_it", branches_scenario).await;
}

/// Every key anywhere in the answer that tells a cost.
fn costs(value: &Value) -> Vec<String> {
    match value {
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, v)| {
                let own = (["cost", "cogs", "stock_value"]
                    .iter()
                    .any(|w| key.contains(w))
                    && !v.is_null())
                .then(|| key.clone());
                own.into_iter().chain(costs(v)).collect::<Vec<_>>()
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(costs).collect(),
        _ => Vec::new(),
    }
}

async fn costs_scenario(db: PgPool) {
    let (app, owner) = new_shop(db.clone(), "toko").await;
    let branch = first_branch(&app, &owner).await;
    let variant = stocked_product(&app, &owner, &[branch]).await;
    for sql in [
        "UPDATE product_variants SET standard_cost = 9000",
        "UPDATE stock_movements SET unit_cost = 9000",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }
    hire(&app, &owner, "kasir@toko.test", "staff").await;
    let staff = sign_in(&app, "kasir@toko.test").await;
    let (status, body) = call(&app, Method::POST, "/api/v1/orders", &staff, sale(variant)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(costs(&body), Vec::<String>::new(), "{body}");
    let order = format!("/api/v1/orders/{}", body["data"]["id"]);
    let (_, list) = get(&app, &owner, "/api/v1/products").await;
    let product = format!("/api/v1/products/{}", list["data"][0]["id"]);

    for path in [
        "/api/v1/products",
        &product,
        "/api/v1/products/lookup?code=KS-1",
        &format!("/api/v1/inventory?branch_id={branch}"),
        &format!("/api/v1/inventory/stats?branch_id={branch}"),
        "/api/v1/inventory/movements",
        "/api/v1/orders",
        &order,
    ] {
        let (status, body) = get(&app, &staff, path).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        assert_eq!(costs(&body), Vec::<String>::new(), "{path}: {body}");
        let (_, body) = get(&app, &owner, path).await;
        assert!(
            !costs(&body).is_empty(),
            "the owner sees them: {path}: {body}"
        );
    }
}

#[tokio::test]
async fn staff_do_not_see_costs() {
    common::with_database("nexpos_limit_cost_it", costs_scenario).await;
}

async fn discount_scenario(db: PgPool) {
    let (app, owner) = new_shop(db, "toko").await;
    let branch = first_branch(&app, &owner).await;
    let variant = stocked_product(&app, &owner, &[branch]).await;
    hire(&app, &owner, "kasir@toko.test", "staff").await;
    let staff = sign_in(&app, "kasir@toko.test").await;

    let mut cheap = sale(variant);
    cheap["items"][0]["discount_amount"] = json!(17_000);
    let mut draft = sale(variant);
    draft["payments"] = json!([]);
    let (_, body) = call(&app, Method::POST, "/api/v1/orders", &staff, draft).await;
    let draft = format!("/api/v1/orders/{}", body["data"]["id"]);
    let change = json!({"items": cheap["items"]});
    for (method, path, body) in [
        (Method::POST, "/api/v1/orders/preview", change.clone()),
        (Method::POST, "/api/v1/orders", cheap),
        (Method::PUT, draft.as_str(), change),
    ] {
        let (status, answer) = call(&app, method.clone(), path, &staff, body.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {answer}");
        let (status, answer) = call(&app, method, path, &owner, body).await;
        assert!(status.is_success(), "{path}: {answer}");
    }

    // A promotion is the shop's own discount: staff may use it, when asked for.
    let promo = json!({
        "code": "Hemat5", "name": "Hemat", "type": "discount", "discount_type": "fixed",
        "discount_value": 5000, "start_at": "2020-01-01T00:00:00Z", "is_active": true,
    });
    let (status, body) = call(&app, Method::POST, "/api/v1/promotions", &owner, promo).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    for (code, total) in [
        (Value::Null, 18_000),
        (json!(""), 18_000),
        (json!("SALAH"), 18_000),
        (json!("HEMAT5"), 13_000),
        (json!(" hemat5 "), 13_000),
    ] {
        let mut order = sale(variant);
        order["promo_code"] = code.clone();
        let (_, body) = call(
            &app,
            Method::POST,
            "/api/v1/orders/preview",
            &staff,
            order.clone(),
        )
        .await;
        assert_eq!(body["data"]["grand_total"], total, "{code}: {body}");
        order["payments"] = json!([]);
        let (_, body) = call(&app, Method::POST, "/api/v1/orders", &staff, order).await;
        assert_eq!(body["data"]["grand_total"], total, "{code}: {body}");
    }
}

#[tokio::test]
async fn discounts_are_given_not_taken() {
    common::with_database("nexpos_limit_disc_it", discount_scenario).await;
}
