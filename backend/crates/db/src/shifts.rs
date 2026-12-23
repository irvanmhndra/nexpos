//! `shifts`, like the Go repository.

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sqlx::{PgExecutor, PgPool, Postgres, QueryBuilder};

use crate::CompanyId;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Shift {
    pub id: i64,
    pub company_id: CompanyId,
    pub branch_id: i64,
    pub cashier_id: i64,
    pub status: String,
    pub opening_float: Decimal,
    pub closing_float: Decimal,
    pub expected_cash: Decimal,
    pub actual_cash: Option<Decimal>,
    pub cash_difference: Option<Decimal>,
    pub notes: Option<String>,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct ListFilter<'a> {
    pub branch_id: Option<i64>,
    pub cashier_id: Option<i64>,
    pub status: &'a str,
    pub date_from: &'a str,
    pub date_to: &'a str,
    pub limit: i64,
    pub offset: i64,
}

const COLUMNS: &str = "id, company_id, branch_id, cashier_id, status, opening_float, closing_float, \
     expected_cash, actual_cash, cash_difference, notes, opened_at, closed_at, created_at, updated_at";

pub async fn get(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    id: i64,
) -> sqlx::Result<Option<Shift>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM shifts WHERE id = $1 AND company_id = $2"
    )))
    .bind(id)
    .bind(company_id)
    .fetch_optional(db)
    .await
}

/// Locks the shift until the transaction ends.
pub async fn lock(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    id: i64,
) -> sqlx::Result<Option<Shift>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM shifts WHERE id = $1 AND company_id = $2 FOR NO KEY UPDATE"
    )))
    .bind(id)
    .bind(company_id)
    .fetch_optional(db)
    .await
}

pub struct OpenShift {
    pub id: i64,
    pub cashier_id: i64,
}

/// The shifts open at a branch, newest first, kept open until the transaction ends.
pub async fn share_open(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    branch_id: i64,
) -> sqlx::Result<Vec<OpenShift>> {
    sqlx::query_as!(
        OpenShift,
        "SELECT id, cashier_id FROM shifts \
         WHERE company_id = $1 AND branch_id = $2 AND status = 'open' \
         ORDER BY opened_at DESC, id DESC FOR SHARE",
        company_id.0,
        branch_id
    )
    .fetch_all(db)
    .await
}

/// Cash paid into the shift's drawer less the cash given back from it, whenever
/// its sale was.
pub async fn cash(db: impl PgExecutor<'_>, id: i64) -> sqlx::Result<Decimal> {
    sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount) FILTER (WHERE shift_id = $1), 0) \
              - COALESCE(SUM(refunded_amount) FILTER (WHERE refund_shift_id = $1), 0) AS \"cash!\" \
         FROM payments \
         WHERE (shift_id = $1 OR refund_shift_id = $1) AND method = 'cash' AND status != 'failed'",
        id
    )
    .fetch_one(db)
    .await
}

pub async fn open_shift(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    branch_id: i64,
    cashier_id: i64,
) -> sqlx::Result<Option<Shift>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM shifts \
         WHERE company_id = $1 AND branch_id = $2 AND cashier_id = $3 AND status = 'open' \
         ORDER BY opened_at DESC LIMIT 1"
    )))
    .bind(company_id)
    .bind(branch_id)
    .bind(cashier_id)
    .fetch_optional(db)
    .await
}

pub async fn create(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    branch_id: i64,
    cashier_id: i64,
    opening_float: Decimal,
    opened_at: DateTime<Utc>,
) -> sqlx::Result<Shift> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO shifts (company_id, branch_id, cashier_id, status, opening_float, closing_float, expected_cash, opened_at) \
         VALUES ($1, $2, $3, 'open', $4, 0, 0, $5) RETURNING {COLUMNS}"
    )))
    .bind(company_id)
    .bind(branch_id)
    .bind(cashier_id)
    .bind(opening_float)
    .bind(opened_at)
    .fetch_one(db)
    .await
}

pub async fn close(db: impl PgExecutor<'_>, s: &Shift) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE shifts SET status = $1, closing_float = $2, expected_cash = $3, actual_cash = $4, \
             cash_difference = $5, notes = $6, closed_at = $7, updated_at = NOW() \
         WHERE id = $8 AND company_id = $9",
        &s.status,
        s.closing_float,
        s.expected_cash,
        s.actual_cash,
        s.cash_difference,
        s.notes.as_deref(),
        s.closed_at,
        s.id,
        s.company_id.0
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Dates are bound as text and cast, so an unparseable one is an error from Postgres.
pub async fn list(
    db: &PgPool,
    company_id: CompanyId,
    f: &ListFilter<'_>,
) -> sqlx::Result<(Vec<Shift>, i64)> {
    let filter = |q: &mut QueryBuilder<Postgres>| {
        q.push(" WHERE company_id = ").push_bind(company_id);
        if let Some(branch) = f.branch_id {
            q.push(" AND branch_id = ").push_bind(branch);
        }
        if let Some(cashier) = f.cashier_id {
            q.push(" AND cashier_id = ").push_bind(cashier);
        }
        if !f.status.is_empty() {
            q.push(" AND status = ").push_bind(f.status.to_owned());
        }
        if !f.date_from.is_empty() {
            q.push(" AND opened_at >= ")
                .push_bind(f.date_from.to_owned())
                .push("::timestamptz");
        }
        if !f.date_to.is_empty() {
            q.push(" AND opened_at < ")
                .push_bind(f.date_to.to_owned())
                .push("::timestamptz");
        }
    };
    let mut count = QueryBuilder::new("SELECT COUNT(*) FROM shifts");
    filter(&mut count);
    let total: i64 = count.build_query_scalar().fetch_one(db).await?;

    let mut rows = QueryBuilder::new(format!("SELECT {COLUMNS} FROM shifts"));
    filter(&mut rows);
    rows.push(" ORDER BY opened_at DESC LIMIT ")
        .push_bind(f.limit)
        .push(" OFFSET ")
        .push_bind(f.offset);
    Ok((rows.build_query_as().fetch_all(db).await?, total))
}
