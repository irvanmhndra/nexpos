//! What nexpos does, apart from how it's asked to: each function is one use case,
//! owning its transaction and the order of its steps. The rules it applies are in
//! `nexpos-domain`, the SQL in `nexpos-db`, and the HTTP side in `nexpos-http`.
//!
//! Only flows with real steps live here. Reads and plain saves go straight from a
//! handler to `nexpos-db`; a pass-through layer would add nothing.
//!
//! Each module has its own `Error`, one variant per way the use case can refuse.

pub mod branches;
pub mod orders;
pub mod purchase_orders;
pub mod stock_opnames;
pub mod users;

use nexpos_db::CompanyId;

/// Who is doing it, and where.
#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub company_id: CompanyId,
    pub branch_id: i64,
    pub user_id: i64,
}
