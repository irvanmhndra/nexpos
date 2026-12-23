//! A day is a plain date, not a moment: web forms and pages take it as it is.

mod common;
mod shop;

use axum::http::{Method, StatusCode};
use chrono::{Days, NaiveDate, Utc};
use serde_json::{Value, json};
use shop::call;
use sqlx::PgPool;

async fn scenario(db: PgPool) {
    let (app, token) = shop::new_shop(db, "toko").await;
    let branch = shop::first_branch(&app, &token).await;
    let day = "2026-12-23";

    let expense = json!({"amount": 5_000, "description": "Es batu", "expense_date": day});
    let (_, body) = call(&app, Method::POST, "/api/v1/expenses", &token, expense).await;
    assert_eq!(body["data"]["expense_date"], day, "{body}");
    let (_, body) = call(&app, Method::GET, "/api/v1/expenses", &token, Value::Null).await;
    assert_eq!(body["data"][0]["expense_date"], day, "{body}");

    let expense = json!({"amount": 5_000, "description": "Es batu", "expense_date": "kemarin"});
    let (status, body) = call(&app, Method::POST, "/api/v1/expenses", &token, expense).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    let settlement = json!({"branch_id": branch, "settlement_date": day});
    let path = "/api/v1/daily-settlements";
    let (_, body) = call(&app, Method::POST, path, &token, settlement).await;
    assert_eq!(body["data"]["settlement_date"], day, "{body}");

    let variant = shop::stocked_product(&app, &token, &[branch]).await;
    let sale = shop::sale(variant);
    call(&app, Method::POST, "/api/v1/orders", &token, sale).await;
    let today = Utc::now().date_naive();
    let (from, to) = (today - Days::new(1), today + Days::new(1));
    let path = format!("/api/v1/reports/sales-trend?date_from={from}&date_to={to}");
    let (_, body) = call(&app, Method::GET, &path, &token, Value::Null).await;
    let date = body["data"]["data"][0]["date"].as_str().unwrap();
    assert!(date.parse::<NaiveDate>().is_ok(), "{body}");
}

#[tokio::test]
async fn days_are_plain_dates() {
    common::with_database("nexpos_dates_it", scenario).await;
}
