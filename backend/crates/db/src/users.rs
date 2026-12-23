//! Managing `users` within a company, like the Go `userRepository`.

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor, PgPool, Postgres, QueryBuilder};

use crate::CompanyId;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: i64,
    pub company_id: CompanyId,
    pub role_id: Option<i64>,
    pub email: String,
    pub name: String,
    pub status: String,
    pub all_branches: bool,
    /// The branches of a user who doesn't work in all of them, the default first.
    pub branch_ids: Vec<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const COLUMNS: &str = "id, company_id, role_id, email, name, status, all_branches, created_at, updated_at, \
     CASE WHEN all_branches THEN '{}' ELSE ARRAY( \
         SELECT ub.branch_id FROM user_branches ub WHERE ub.user_id = users.id \
         ORDER BY ub.is_default DESC, ub.branch_id) END AS branch_ids";

pub async fn get(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    id: i64,
) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM users WHERE id = $1 AND company_id = $2"
    )))
    .bind(id)
    .bind(company_id)
    .fetch_optional(db)
    .await
}

pub struct ListFilter<'a> {
    /// Part of a name or email.
    pub search: &'a str,
    pub status: &'a str,
    pub limit: i64,
    pub offset: i64,
}

pub async fn list(
    db: &PgPool,
    company_id: CompanyId,
    f: &ListFilter<'_>,
) -> sqlx::Result<(Vec<UserRow>, i64)> {
    let filter = |q: &mut QueryBuilder<Postgres>| {
        q.push(" WHERE company_id = ").push_bind(company_id);
        if !f.search.is_empty() {
            let pattern = format!("%{}%", f.search);
            q.push(" AND (name ILIKE ")
                .push_bind(pattern.clone())
                .push(" OR email ILIKE ")
                .push_bind(pattern)
                .push(")");
        }
        if !f.status.is_empty() {
            q.push(" AND status = ").push_bind(f.status.to_owned());
        }
    };
    let mut count = QueryBuilder::new("SELECT COUNT(*) FROM users");
    filter(&mut count);
    let total: i64 = count.build_query_scalar().fetch_one(db).await?;

    let mut rows = QueryBuilder::new(format!("SELECT {COLUMNS} FROM users"));
    filter(&mut rows);
    rows.push(" ORDER BY created_at DESC LIMIT ")
        .push_bind(f.limit)
        .push(" OFFSET ")
        .push_bind(f.offset);
    Ok((rows.build_query_as().fetch_all(db).await?, total))
}

pub async fn email_taken(
    db: impl PgExecutor<'_>,
    email: &str,
    exclude_id: i64,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM users WHERE email = $1 AND id != $2) AS \"exists!\"",
        email,
        exclude_id
    )
    .fetch_one(db)
    .await
}

/// A new active user.
pub async fn create(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    role_id: i64,
    email: &str,
    password_hash: &str,
    name: &str,
) -> sqlx::Result<UserRow> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO users (company_id, role_id, email, password_hash, name, status, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, 'active', NOW(), NOW()) RETURNING {COLUMNS}"
    )))
    .bind(company_id)
    .bind(role_id)
    .bind(email)
    .bind(password_hash)
    .bind(name)
    .fetch_one(db)
    .await
}

/// `true` if a row was updated.
pub async fn update(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    id: i64,
    role_id: Option<i64>,
    email: &str,
    name: &str,
) -> sqlx::Result<bool> {
    let res = sqlx::query!(
        "UPDATE users SET email = $1, name = $2, role_id = $3, updated_at = NOW() \
         WHERE id = $4 AND company_id = $5",
        email,
        name,
        role_id,
        id,
        company_id.0
    )
    .execute(db)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// `true` if a row was updated.
pub async fn update_status(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    id: i64,
    status: &str,
) -> sqlx::Result<bool> {
    let res = sqlx::query!(
        "UPDATE users SET status = $1, updated_at = NOW() WHERE id = $2 AND company_id = $3",
        status,
        id,
        company_id.0
    )
    .execute(db)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// `true` if a row was deleted.
pub async fn delete(db: impl PgExecutor<'_>, company_id: CompanyId, id: i64) -> sqlx::Result<bool> {
    let res = sqlx::query!(
        "DELETE FROM users WHERE id = $1 AND company_id = $2",
        id,
        company_id.0
    )
    .execute(db)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// Limits the user to these branches, the first being where they start. Without
/// any, they work in all of them.
pub async fn set_branches(
    conn: &mut PgConnection,
    id: i64,
    branch_ids: &[i64],
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE users SET all_branches = $1 WHERE id = $2",
        branch_ids.is_empty(),
        id
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!("DELETE FROM user_branches WHERE user_id = $1", id)
        .execute(&mut *conn)
        .await?;
    sqlx::query!(
        "INSERT INTO user_branches (user_id, branch_id, is_default) \
         SELECT $1, b.id, b.position = 1 FROM UNNEST($2::bigint[]) WITH ORDINALITY AS b(id, position)",
        id,
        branch_ids
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}
