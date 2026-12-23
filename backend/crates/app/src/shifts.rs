//! The drawer: which shift a payment's cash belongs to, and closing one.
//!
//! A payment is recorded while its shift is share-locked, and closing locks the
//! shift for itself, so no payment slips in between the count and the close.

use chrono::Utc;
use nexpos_db::{
    CompanyId,
    shifts::{self as db, Shift},
};
use rust_decimal::Decimal;
use sqlx::{PgConnection, PgExecutor, PgPool};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Shift not found")]
    NotFound,
    #[error("Shift is not open")]
    NotOpen,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// Where money changes hands.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Till {
    pub company_id: CompanyId,
    pub branch_id: i64,
    pub user_id: i64,
}

/// The open shift whose drawer the money goes into or comes out of: the user's own,
/// else the one it was paid into, else the only one open at the branch. `None` when
/// that leaves a guess.
pub(crate) async fn drawer(
    conn: &mut PgConnection,
    till: Till,
    paid_into: Option<i64>,
) -> sqlx::Result<Option<i64>> {
    let open = db::share_open(&mut *conn, till.company_id, till.branch_id).await?;
    let own = open.iter().find(|s| s.cashier_id == till.user_id);
    let same = || open.iter().find(|s| Some(s.id) == paid_into);
    let only = || (open.len() == 1).then(|| &open[0]);
    Ok(own.or_else(same).or_else(only).map(|s| s.id))
}

/// What an open shift's drawer should hold now.
pub async fn expected_cash(db: impl PgExecutor<'_>, shift: &Shift) -> sqlx::Result<Decimal> {
    Ok(shift.opening_float + db::cash(db, shift.id).await?)
}

/// Closes the shift with what was counted, and records the difference.
pub async fn close(
    db: &PgPool,
    company_id: CompanyId,
    id: i64,
    counted: Decimal,
    notes: Option<String>,
) -> Result<(), Error> {
    let mut tx = db.begin().await?;
    let mut shift = db::lock(&mut *tx, company_id, id)
        .await?
        .ok_or(Error::NotFound)?;
    if shift.status != "open" {
        return Err(Error::NotOpen);
    }
    let expected = expected_cash(&mut *tx, &shift).await?;
    shift.status = "closed".to_owned();
    shift.closing_float = counted;
    shift.expected_cash = expected;
    shift.actual_cash = Some(counted);
    shift.cash_difference = Some(counted - expected);
    shift.notes = notes;
    shift.closed_at = Some(Utc::now());
    db::close(&mut *tx, &shift).await?;
    tx.commit().await?;
    Ok(())
}
