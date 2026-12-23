//! SQL for the nexpos Rust API. The schema is owned by the Go API's migrations
//! (`backend-go/migrations`); these queries read and write it as-is.

pub mod access;
pub mod auth;
pub mod branches;
pub mod categories;
pub mod company_settings;
pub mod customers;
pub mod daily_settlements;
pub mod expenses;
pub mod orders;
pub mod platform;
pub mod products;
pub mod promotions;
pub mod purchase_orders;
pub mod receipts;
pub mod reports;
pub mod shifts;
pub mod stock;
pub mod stock_opnames;
pub mod suppliers;
pub mod users;

use std::time::Duration;

use serde::Serialize;
use sqlx::{
    Executor, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

/// The server's pool. Lazy: the server starts even while Postgres is down, and
/// `/health` reports it.
///
/// The time limits are Postgres's own, because dropping a request doesn't stop
/// the query it started: a runaway statement would hold its connection, and a
/// stalled transaction its locks. They are below the HTTP timeout (30s).
///
/// sqlx starts every session in UTC; SQL such as `DATE(created_at)` depends on
/// the business's zone, so each connection is switched to `zone` (an IANA name).
pub fn connect(options: PgConnectOptions, zone: &str) -> PgPool {
    let session_zone = format!("SET TIME ZONE '{zone}'");
    PgPoolOptions::new()
        .max_connections(25)
        .acquire_timeout(Duration::from_secs(5))
        .max_lifetime(Duration::from_secs(5 * 60))
        .after_connect(move |conn, _| {
            let sql = session_zone.clone();
            Box::pin(async move { conn.execute(sqlx::AssertSqlSafe(sql)).await.map(|_| ()) })
        })
        .connect_lazy_with(options.options([
            ("statement_timeout", "15s"),
            ("idle_in_transaction_session_timeout", "25s"),
        ]))
}

/// Whether a delete failed because other rows still point at this one. Postgres
/// reports that as 23503, or as 23001 when the reference is `ON DELETE RESTRICT`.
pub fn is_still_referenced(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .and_then(|e| e.code())
        .is_some_and(|code| matches!(code.as_ref(), "23503" | "23001"))
}

/// The tenant a request acts for. It only ever comes out of the database, by way
/// of a session or a scoped lookup in the platform panel: nothing outside this
/// crate can make one from a number, and it can't be mistaken for another id.
///
/// ```compile_fail
/// let id = nexpos_db::CompanyId(1);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct CompanyId(i64);

impl From<CompanyId> for i64 {
    fn from(id: CompanyId) -> Self {
        id.0
    }
}
