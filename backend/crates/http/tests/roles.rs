//! Who may do what: the owner everything, an admin nearly everything, staff only
//! what selling takes.

mod common;
mod shop;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::{Value, json};
use shop::{call, first_branch, new_shop, sale, stocked_product};
use sqlx::PgPool;

const PASSWORD: &str = "staff-password";

async fn role(app: &Router, token: &str, code: &str) -> i64 {
    let (status, body) = call(app, Method::GET, "/api/v1/roles", token, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let roles = body["data"].as_array().unwrap();
    roles.iter().find(|r| r["code"] == code).unwrap()["id"]
        .as_i64()
        .unwrap()
}

/// Adds a user through the API. Returns their id.
async fn hire(app: &Router, token: &str, email: &str, code: &str) -> i64 {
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

async fn sign_in(app: &Router, email: &str) -> String {
    let login = json!({"email": email, "password": PASSWORD});
    let (status, body) = call(app, Method::POST, "/api/v1/auth/login", "", login).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["data"]["access_token"].as_str().unwrap().to_owned()
}

async fn status_of(app: &Router, token: &str, method: Method, path: &str) -> StatusCode {
    call(app, method, path, token, json!({})).await.0
}

/// Every route a role may not use. `1` stands for any id: the role is checked first.
const STAFF_MAY_NOT: &[(Method, &str)] = &[
    (Method::GET, "/api/v1/users"),
    (Method::POST, "/api/v1/users"),
    (Method::GET, "/api/v1/users/999"),
    (Method::PUT, "/api/v1/users/999"),
    (Method::PATCH, "/api/v1/users/999/status"),
    (Method::DELETE, "/api/v1/users/999"),
    (Method::GET, "/api/v1/roles"),
    (Method::POST, "/api/v1/branches"),
    (Method::PUT, "/api/v1/branches/1"),
    (Method::DELETE, "/api/v1/branches/1"),
    (Method::PUT, "/api/v1/company-settings"),
    (Method::POST, "/api/v1/products"),
    (Method::PUT, "/api/v1/products/1"),
    (Method::DELETE, "/api/v1/products/1"),
    (Method::POST, "/api/v1/product-categories"),
    (Method::PUT, "/api/v1/product-categories/1"),
    (Method::DELETE, "/api/v1/product-categories/1"),
    (Method::POST, "/api/v1/uploads"),
    (Method::DELETE, "/api/v1/customers/1"),
    (Method::POST, "/api/v1/promotions"),
    (Method::PUT, "/api/v1/promotions/1"),
    (Method::DELETE, "/api/v1/promotions/1"),
    (Method::POST, "/api/v1/orders/1/cancel"),
    (Method::POST, "/api/v1/orders/1/void"),
    (Method::POST, "/api/v1/orders/1/refund"),
    (Method::POST, "/api/v1/inventory/adjust"),
    (Method::PUT, "/api/v1/inventory/1/min-stock"),
    (Method::GET, "/api/v1/stock-opnames"),
    (Method::POST, "/api/v1/stock-opnames"),
    (Method::GET, "/api/v1/stock-opnames/1"),
    (Method::PATCH, "/api/v1/stock-opnames/1/items"),
    (Method::PATCH, "/api/v1/stock-opnames/1/items/1"),
    (Method::POST, "/api/v1/stock-opnames/1/complete"),
    (Method::POST, "/api/v1/stock-opnames/1/cancel"),
    (Method::GET, "/api/v1/suppliers"),
    (Method::POST, "/api/v1/suppliers"),
    (Method::GET, "/api/v1/suppliers/1"),
    (Method::PUT, "/api/v1/suppliers/1"),
    (Method::DELETE, "/api/v1/suppliers/1"),
    (Method::GET, "/api/v1/purchase-orders"),
    (Method::POST, "/api/v1/purchase-orders"),
    (Method::GET, "/api/v1/purchase-orders/1"),
    (Method::POST, "/api/v1/purchase-orders/1/receive"),
    (Method::GET, "/api/v1/expense-categories"),
    (Method::POST, "/api/v1/expense-categories"),
    (Method::PUT, "/api/v1/expense-categories/1"),
    (Method::DELETE, "/api/v1/expense-categories/1"),
    (Method::GET, "/api/v1/expenses"),
    (Method::POST, "/api/v1/expenses"),
    (Method::GET, "/api/v1/expenses/summary"),
    (Method::GET, "/api/v1/expenses/1"),
    (Method::PUT, "/api/v1/expenses/1"),
    (Method::DELETE, "/api/v1/expenses/1"),
    (Method::GET, "/api/v1/daily-settlements"),
    (Method::POST, "/api/v1/daily-settlements"),
    (Method::GET, "/api/v1/daily-settlements/report"),
    (Method::GET, "/api/v1/daily-settlements/1"),
    (Method::PATCH, "/api/v1/daily-settlements/1/items"),
    (Method::PATCH, "/api/v1/daily-settlements/1/items/1"),
    (Method::POST, "/api/v1/daily-settlements/1/finalize"),
    (Method::GET, "/api/v1/reports/summary"),
    (Method::GET, "/api/v1/reports/sales-trend"),
    (Method::GET, "/api/v1/reports/top-products"),
    (Method::GET, "/api/v1/reports/category-revenue"),
    (Method::GET, "/api/v1/reports/payment-methods"),
    (Method::GET, "/api/v1/reports/hourly-sales"),
];

const ADMIN_MAY_NOT: &[(Method, &str)] = &[
    (Method::PUT, "/api/v1/company-settings"),
    (Method::DELETE, "/api/v1/users/999"),
];

async fn roles_are_enforced(db: PgPool) {
    let (app, owner) = new_shop(db, "toko").await;
    hire(&app, &owner, "kasir@toko.test", "staff").await;
    hire(&app, &owner, "admin@toko.test", "admin").await;
    let staff = sign_in(&app, "kasir@toko.test").await;
    let admin = sign_in(&app, "admin@toko.test").await;

    for (method, path) in STAFF_MAY_NOT {
        let got = |token| status_of(&app, token, method.clone(), path);
        assert_eq!(
            got(&staff).await,
            StatusCode::FORBIDDEN,
            "staff {method} {path}"
        );
        // The owner gets as far as the request itself.
        assert_ne!(
            got(&owner).await,
            StatusCode::FORBIDDEN,
            "owner {method} {path}"
        );
        let refused = ADMIN_MAY_NOT.contains(&(method.clone(), path));
        assert_eq!(
            got(&admin).await == StatusCode::FORBIDDEN,
            refused,
            "admin {method} {path}"
        );
    }
}

async fn staff_can_sell(db: PgPool) {
    let (app, owner) = new_shop(db, "toko").await;
    let branch = first_branch(&app, &owner).await;
    let variant = stocked_product(&app, &owner, &[branch]).await;
    hire(&app, &owner, "kasir@toko.test", "staff").await;
    let staff = sign_in(&app, "kasir@toko.test").await;

    for path in [
        "/api/v1/auth/me",
        "/api/v1/branches",
        "/api/v1/company-settings",
        "/api/v1/products",
        "/api/v1/product-categories/all",
        "/api/v1/customers",
        "/api/v1/promotions",
        "/api/v1/inventory",
        "/api/v1/inventory/stats",
        "/api/v1/shifts/current",
        "/api/v1/orders",
    ] {
        assert_eq!(
            status_of(&app, &staff, Method::GET, path).await,
            StatusCode::OK,
            "{path}"
        );
    }
    let shift = json!({"branch_id": branch, "opening_float": 50000});
    let (status, body) = call(&app, Method::POST, "/api/v1/shifts", &staff, shift).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let customer = json!({"name": "Budi", "code": "C-1"});
    let (status, body) = call(&app, Method::POST, "/api/v1/customers", &staff, customer).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let (status, body) = call(&app, Method::POST, "/api/v1/orders", &staff, sale(variant)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let order = format!("/api/v1/orders/{}", body["data"]["id"]);
    assert_eq!(
        status_of(&app, &staff, Method::GET, &order).await,
        StatusCode::OK
    );
}

/// Cashiers don't see, or close, each other's drawer.
async fn shifts_are_ones_own(db: PgPool) {
    let (app, owner) = new_shop(db, "toko").await;
    let branch = first_branch(&app, &owner).await;
    hire(&app, &owner, "sari@toko.test", "staff").await;
    hire(&app, &owner, "budi@toko.test", "staff").await;
    let sari = sign_in(&app, "sari@toko.test").await;
    let budi = sign_in(&app, "budi@toko.test").await;
    let open = json!({"branch_id": branch, "opening_float": 50000});
    let (_, body) = call(&app, Method::POST, "/api/v1/shifts", &sari, open).await;
    let shift = format!("/api/v1/shifts/{}", body["data"]["id"]);
    let sari_id = body["data"]["cashier_id"].as_i64().unwrap();

    let list = format!("/api/v1/shifts?cashier_id={sari_id}");
    for (who, token, sees) in [("sari", &sari, 1), ("budi", &budi, 0), ("owner", &owner, 1)] {
        let (_, body) = call(&app, Method::GET, &list, token, Value::Null).await;
        assert_eq!(
            body["data"].as_array().unwrap().len(),
            sees,
            "{who}: {body}"
        );
    }
    assert_eq!(
        status_of(&app, &budi, Method::GET, &shift).await,
        StatusCode::NOT_FOUND
    );
    let close = format!("{shift}/close");
    let cash = json!({"actual_cash": 50000});
    let (status, _) = call(&app, Method::POST, &close, &budi, cash.clone()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, body) = call(&app, Method::POST, &close, &owner, cash).await;
    assert_eq!(status, StatusCode::OK, "a manager closes it: {body}");
}

async fn owners_are_protected(db: PgPool) {
    let (app, owner) = new_shop(db.clone(), "toko").await;
    let (_, me) = call(&app, Method::GET, "/api/v1/auth/me", &owner, Value::Null).await;
    assert_eq!(me["data"]["role"], "owner");
    let owner_path = format!("/api/v1/users/{}", me["data"]["id"]);
    let owner_status = format!("{owner_path}/status");
    let admin_id = hire(&app, &owner, "admin@toko.test", "admin").await;
    let admin_path = format!("/api/v1/users/{admin_id}");
    let admin = sign_in(&app, "admin@toko.test").await;
    let owner_role = role(&app, &owner, "owner").await;
    let staff_role = role(&app, &owner, "staff").await;
    let off = json!({"status": "inactive"});

    // An admin can't become an owner, make one, or touch one.
    let promote = json!({"role_id": owner_role});
    let new_owner = json!({"name": "Baru", "email": "b@toko.test", "password": PASSWORD, "role_id": owner_role});
    for (method, path, body) in [
        (Method::PUT, admin_path.as_str(), promote.clone()),
        (Method::POST, "/api/v1/users", new_owner),
        (
            Method::PUT,
            &owner_path,
            json!({"email": "admin2@toko.test"}),
        ),
        (Method::PATCH, &owner_status, off.clone()),
    ] {
        let (status, body) = call(&app, method, path, &admin, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
    }

    // The last owner stays one, and stays.
    for (method, path, body) in [
        (Method::PUT, &owner_path, json!({"role_id": staff_role})),
        (Method::PATCH, &owner_status, off.clone()),
        (Method::DELETE, &owner_path, Value::Null),
    ] {
        let (status, body) = call(&app, method, path, &owner, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
    }

    // With a second owner, the first may step down.
    let (status, body) = call(&app, Method::PUT, &admin_path, &owner, promote).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["role_id"], owner_role);
    let step_down = json!({"role_id": staff_role});
    let (status, body) = call(&app, Method::PUT, &owner_path, &owner, step_down).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // It counts from the next request on.
    let users = status_of(&app, &owner, Method::GET, "/api/v1/users").await;
    assert_eq!(users, StatusCode::FORBIDDEN);
}

async fn accounts(db: PgPool) {
    let (other_app, other) = new_shop(db.clone(), "lain").await;
    let (app, owner) = new_shop(db.clone(), "toko").await;
    let kasir = hire(&app, &owner, "kasir@toko.test", "staff").await;
    let kasir_path = format!("/api/v1/users/{kasir}");
    let staff = sign_in(&app, "kasir@toko.test").await;

    // Without a role the user is staff; a role of another company doesn't exist here.
    let plain = json!({"name": "Polos", "email": "polos@toko.test", "password": PASSWORD});
    let (_, body) = call(&app, Method::POST, "/api/v1/users", &owner, plain).await;
    assert_eq!(body["data"]["role_id"], role(&app, &owner, "staff").await);
    let foreign: i64 = sqlx::query_scalar(
        "INSERT INTO roles (company_id, code, name) \
         SELECT company_id, 'owner', 'Bos' FROM users WHERE email = 'owner@lain.test' RETURNING id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let give = json!({"role_id": foreign});
    let (status, body) = call(&app, Method::PUT, &kasir_path, &owner, give.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    // Nor does a company's own role named "owner" allow anything by itself.
    let bos = hire(&other_app, &other, "bos@lain.test", "staff").await;
    let bos_path = format!("/api/v1/users/{bos}");
    let (status, body) = call(&other_app, Method::PUT, &bos_path, &other, give).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let bos = sign_in(&other_app, "bos@lain.test").await;
    let (_, me) = call(
        &other_app,
        Method::GET,
        "/api/v1/auth/me",
        &bos,
        Value::Null,
    )
    .await;
    assert_eq!(me["data"]["permissions"], json!([]));

    // Everyone edits their own profile, but not their role.
    let rename = json!({"name": "Sari"});
    let (status, body) = call(&app, Method::PUT, &kasir_path, &staff, rename).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let admin_role = role(&app, &owner, "admin").await;
    let promote = json!({"name": "Sari", "role_id": admin_role});
    let (status, _) = call(&app, Method::PUT, &kasir_path, &staff, promote).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Someone who sold can't be deleted, only deactivated, which ends their session.
    let branch = first_branch(&app, &owner).await;
    let variant = stocked_product(&app, &owner, &[branch]).await;
    let (status, body) = call(&app, Method::POST, "/api/v1/orders", &staff, sale(variant)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let (status, body) = call(&app, Method::DELETE, &kasir_path, &owner, Value::Null).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let off = json!({"status": "inactive"});
    let path = format!("{kasir_path}/status");
    let (status, body) = call(&app, Method::PATCH, &path, &owner, off).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let orders = status_of(&app, &staff, Method::GET, "/api/v1/orders").await;
    assert_eq!(orders, StatusCode::UNAUTHORIZED);
}

async fn users_can_be_found(db: PgPool) {
    let (app, owner) = new_shop(db, "toko").await;
    let kasir = hire(&app, &owner, "kasir@toko.test", "staff").await;
    let off = json!({"status": "inactive"});
    let path = format!("/api/v1/users/{kasir}/status");
    call(&app, Method::PATCH, &path, &owner, off).await;
    for (query, found) in [
        ("", 2),
        ("?search=KASIR", 1),
        ("?search=owner", 1),
        ("?search=nobody", 0),
        ("?status=inactive", 1),
        ("?status=active&search=kasir", 0),
    ] {
        let path = format!("/api/v1/users{query}");
        let (_, body) = call(&app, Method::GET, &path, &owner, Value::Null).await;
        assert_eq!(
            body["data"].as_array().unwrap().len(),
            found,
            "{query}: {body}"
        );
        assert_eq!(
            body["meta"]["pagination"]["total_records"], found,
            "{query}"
        );
    }
}

#[tokio::test]
async fn users_are_searched_and_filtered() {
    common::with_database("nexpos_user_list_it", users_can_be_found).await;
}

#[tokio::test]
async fn each_role_does_only_what_it_may() {
    common::with_database("nexpos_roles_it", roles_are_enforced).await;
}

#[tokio::test]
async fn staff_can_do_all_that_selling_takes() {
    common::with_database("nexpos_role_sell_it", staff_can_sell).await;
}

#[tokio::test]
async fn cashiers_see_only_their_own_shifts() {
    common::with_database("nexpos_role_shift_it", shifts_are_ones_own).await;
}

#[tokio::test]
async fn a_company_keeps_its_owner() {
    common::with_database("nexpos_role_owner_it", owners_are_protected).await;
}

#[tokio::test]
async fn accounts_follow_their_role() {
    common::with_database("nexpos_role_account_it", accounts).await;
}
