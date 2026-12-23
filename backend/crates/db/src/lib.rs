//! SQL for the nexpos Rust API. The schema is owned by the Go API's migrations
//! (`backend-go/migrations`); these queries read and write it as-is.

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

use serde::Serialize;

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
