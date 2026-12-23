//! Users, companies, branches, roles, and sessions as the auth flow needs them.
//! Mirrors the Go repositories, so rows written here look the same to Go.

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};

use crate::CompanyId;

#[derive(Debug, Clone)]
pub struct User {
    pub id: i64,
    pub company_id: CompanyId,
    pub role_id: Option<i64>,
    pub email: String,
    pub password_hash: String,
    pub name: String,
    pub status: String,
}

impl User {
    pub fn is_active(&self) -> bool {
        self.status == "active"
    }
}

#[derive(Debug, Clone)]
pub struct Company {
    pub id: CompanyId,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Named {
    pub id: i64,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Session {
    pub id: i64,
    pub user_id: i64,
    pub company_id: CompanyId,
    pub branch_id: Option<i64>,
    pub access_token_expires_at: DateTime<Utc>,
    pub refresh_token_expires_at: DateTime<Utc>,
    pub device_info: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

pub struct NewSession<'a> {
    pub user_id: i64,
    pub company_id: CompanyId,
    pub branch_id: Option<i64>,
    pub access_token_hash: &'a str,
    pub access_token_expires_at: DateTime<Utc>,
    pub refresh_token_hash: &'a str,
    pub refresh_token_expires_at: DateTime<Utc>,
    pub device_info: Option<&'a str>,
    pub ip_address: Option<&'a str>,
    pub user_agent: Option<&'a str>,
}

const SESSION_COLUMNS: &str = "id, user_id, company_id, branch_id, access_token_expires_at, \
     refresh_token_expires_at, device_info, ip_address, user_agent";

pub async fn user_by_email(db: impl PgExecutor<'_>, email: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as!(
        User,
        "SELECT id, company_id AS \"company_id: CompanyId\", role_id, email, password_hash, name, status FROM users WHERE email = $1",
        email
    )
    .fetch_optional(db)
    .await
}

pub async fn role_code(db: impl PgExecutor<'_>, role_id: i64) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!("SELECT code FROM roles WHERE id = $1", role_id)
        .fetch_optional(db)
        .await
}

/// The system (company-less) role with this code, e.g. `owner`.
pub async fn system_role(
    db: impl PgExecutor<'_>,
    code: &str,
) -> sqlx::Result<Option<(i64, String)>> {
    sqlx::query!(
        "SELECT id, code FROM roles WHERE code = $1 AND company_id IS NULL",
        code
    )
    .map(|r| (r.id, r.code))
    .fetch_optional(db)
    .await
}

pub async fn company(db: impl PgExecutor<'_>, id: CompanyId) -> sqlx::Result<Company> {
    sqlx::query_as!(
        Company,
        "SELECT id AS \"id: CompanyId\", code, name FROM companies WHERE id = $1",
        id.0
    )
    .fetch_one(db)
    .await
}

pub async fn default_branch(db: impl PgExecutor<'_>, user_id: i64) -> sqlx::Result<Option<Named>> {
    sqlx::query_as!(
        Named,
        "SELECT b.id, b.code, b.name FROM branches b \
         JOIN user_branches ub ON ub.branch_id = b.id \
         WHERE ub.user_id = $1 AND ub.is_default = true LIMIT 1",
        user_id
    )
    .fetch_optional(db)
    .await
}

pub async fn create_company(
    db: impl PgExecutor<'_>,
    code: &str,
    name: &str,
) -> sqlx::Result<Company> {
    sqlx::query_as!(
        Company,
        "INSERT INTO companies (code, name, is_active, created_at, updated_at) \
         VALUES ($1, $2, true, NOW(), NOW()) RETURNING id AS \"id: CompanyId\", code, name",
        code,
        name
    )
    .fetch_one(db)
    .await
}

pub async fn create_branch(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    code: &str,
    name: &str,
) -> sqlx::Result<Named> {
    sqlx::query_as!(
        Named,
        "INSERT INTO branches (company_id, code, name, is_active, created_at, updated_at) \
         VALUES ($1, $2, $3, true, NOW(), NOW()) RETURNING id, code, name",
        company_id.0,
        code,
        name
    )
    .fetch_one(db)
    .await
}

pub async fn create_user(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    role_id: i64,
    email: &str,
    password_hash: &str,
    name: &str,
) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        "INSERT INTO users (company_id, role_id, email, password_hash, name, status, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, 'active', NOW(), NOW()) RETURNING id",
        company_id.0,
        role_id,
        email,
        password_hash,
        name
    )
    .fetch_one(db)
    .await
}

pub async fn assign_branch(
    db: impl PgExecutor<'_>,
    user_id: i64,
    branch_id: i64,
    is_default: bool,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO user_branches (user_id, branch_id, is_default) VALUES ($1, $2, $3)",
        user_id,
        branch_id,
        is_default
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn insert_session(db: impl PgExecutor<'_>, s: &NewSession<'_>) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        "INSERT INTO user_sessions (user_id, company_id, branch_id, \
             access_token_hash, access_token_expires_at, refresh_token_hash, refresh_token_expires_at, \
             is_revoked, device_info, ip_address, user_agent, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, false, $8, $9, $10, NOW()) RETURNING id",
        s.user_id,
        s.company_id.0,
        s.branch_id,
        s.access_token_hash,
        s.access_token_expires_at,
        s.refresh_token_hash,
        s.refresh_token_expires_at,
        s.device_info,
        s.ip_address,
        s.user_agent
    )
    .fetch_one(db)
    .await
}

pub async fn session_by_access_hash(
    db: impl PgExecutor<'_>,
    hash: &str,
) -> sqlx::Result<Option<Session>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {SESSION_COLUMNS} FROM user_sessions WHERE access_token_hash = $1 AND NOT is_revoked"
    )))
    .bind(hash)
    .fetch_optional(db)
    .await
}

pub async fn session_by_refresh_hash(
    db: impl PgExecutor<'_>,
    hash: &str,
) -> sqlx::Result<Option<Session>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {SESSION_COLUMNS} FROM user_sessions WHERE refresh_token_hash = $1 AND NOT is_revoked"
    )))
    .bind(hash)
    .fetch_optional(db)
    .await
}

/// Replaces a session in one transaction. The conditional revoke is the claim:
/// of two concurrent refreshes with the same token only one wins (`true`).
pub async fn rotate_session(
    tx: &mut PgConnection,
    old_id: i64,
    next: &NewSession<'_>,
) -> sqlx::Result<bool> {
    let claimed = sqlx::query!(
        "UPDATE user_sessions SET is_revoked = true WHERE id = $1 AND NOT is_revoked",
        old_id
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if claimed == 0 {
        return Ok(false);
    }
    insert_session(&mut *tx, next).await?;
    Ok(true)
}

pub async fn touch_session(db: impl PgExecutor<'_>, id: i64) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE user_sessions SET last_used_at = NOW() WHERE id = $1",
        id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn revoke_session(db: impl PgExecutor<'_>, id: i64) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE user_sessions SET is_revoked = true WHERE id = $1",
        id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// A session plus what decides whether it may be used: the company's state and
/// whether platform staff opened it.
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub id: i64,
    pub user_id: i64,
    pub company_id: CompanyId,
    /// The session's branch, or the company's first for a user without one.
    pub branch_id: Option<i64>,
    /// The only branches the user may work in, their default first; `None` for all.
    /// Who manages branches works in all of them.
    pub limited_to: Option<Vec<i64>>,
    pub access_token_expires_at: DateTime<Utc>,
    pub company_active: bool,
    pub impersonated_by: Option<i64>,
}

pub async fn auth_context(
    db: impl PgExecutor<'_>,
    access_hash: &str,
) -> sqlx::Result<Option<AuthContext>> {
    sqlx::query_as!(
        AuthContext,
        "SELECT s.id, s.user_id, s.company_id AS \"company_id: CompanyId\", \
             COALESCE(s.branch_id, (SELECT MIN(b.id) FROM branches b WHERE b.company_id = s.company_id AND b.is_active)) \
                 AS \"branch_id?\", \
             CASE WHEN u.all_branches OR EXISTS ( \
                     SELECT 1 FROM roles r WHERE r.id = u.role_id AND r.is_active \
                       AND (r.company_id IS NULL OR r.company_id = u.company_id) \
                       AND ((r.code = 'owner' AND r.company_id IS NULL) OR EXISTS ( \
                         SELECT 1 FROM role_permissions rp JOIN permissions p ON p.id = rp.permission_id \
                         WHERE rp.role_id = r.id AND p.code = 'branches.manage'))) THEN NULL \
                 ELSE ARRAY(SELECT ub.branch_id FROM user_branches ub JOIN branches b ON b.id = ub.branch_id \
                            WHERE ub.user_id = u.id AND b.company_id = u.company_id AND b.is_active \
                            ORDER BY ub.is_default DESC, ub.branch_id) END AS \"limited_to?\", \
             s.access_token_expires_at, \
             c.is_active AS company_active, pi.platform_user_id AS \"impersonated_by?\" \
         FROM user_sessions s \
         JOIN companies c ON c.id = s.company_id \
         JOIN users u ON u.id = s.user_id \
         LEFT JOIN platform_impersonations pi ON pi.session_id = s.id \
         WHERE s.access_token_hash = $1 AND NOT s.is_revoked",
        access_hash
    )
    .fetch_optional(db)
    .await
}

pub async fn company_is_active(db: impl PgExecutor<'_>, id: CompanyId) -> sqlx::Result<bool> {
    sqlx::query_scalar!("SELECT is_active FROM companies WHERE id = $1", id.0)
        .fetch_one(db)
        .await
}

// ============== Sign-in throttling ==============

/// Failed sign-ins since `since`: for this email from this address, and from
/// this address for any email.
pub async fn failed_logins(
    db: impl PgExecutor<'_>,
    email: &str,
    ip: &str,
    since: DateTime<Utc>,
) -> sqlx::Result<(i64, i64)> {
    sqlx::query!(
        "SELECT COUNT(*) FILTER (WHERE email = $1) AS \"for_email!\", COUNT(*) AS \"total!\"
         FROM login_attempts WHERE ip_address = $2 AND attempted_at > $3",
        email,
        ip,
        since
    )
    .map(|r| (r.for_email, r.total))
    .fetch_one(db)
    .await
}

/// Records a failed sign-in, and drops rows nobody will look at again.
pub async fn record_failed_login(db: &sqlx::PgPool, email: &str, ip: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO login_attempts (email, ip_address) VALUES ($1, $2)",
        email,
        ip
    )
    .execute(db)
    .await?;
    sqlx::query!("DELETE FROM login_attempts WHERE attempted_at < NOW() - INTERVAL '1 day'")
        .execute(db)
        .await?;
    Ok(())
}

/// Forgets the failures for this email from this address after a good sign-in.
pub async fn clear_failed_logins(
    db: impl PgExecutor<'_>,
    email: &str,
    ip: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM login_attempts WHERE email = $1 AND ip_address = $2",
        email,
        ip
    )
    .execute(db)
    .await?;
    Ok(())
}

// ============== Passwords ==============

pub async fn user_by_id(db: impl PgExecutor<'_>, id: i64) -> sqlx::Result<Option<User>> {
    sqlx::query_as!(
        User,
        "SELECT id, company_id AS \"company_id: CompanyId\", role_id, email, password_hash, name, status FROM users WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await
}

pub async fn set_password(db: impl PgExecutor<'_>, user_id: i64, hash: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE users SET password_hash = $2, updated_at = NOW() WHERE id = $1",
        user_id,
        hash
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Signs the user out everywhere, except the session `keep` if given.
pub async fn revoke_user_sessions(
    db: impl PgExecutor<'_>,
    user_id: i64,
    keep: Option<i64>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE user_sessions SET is_revoked = true
         WHERE user_id = $1 AND NOT is_revoked AND id IS DISTINCT FROM $2",
        user_id,
        keep
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Reset links requested for the user since `since`.
pub async fn reset_tokens_since(
    db: impl PgExecutor<'_>,
    user_id: i64,
    since: DateTime<Utc>,
) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        "SELECT COUNT(*) AS \"count!\" FROM password_reset_tokens WHERE user_id = $1 AND created_at > $2",
        user_id,
        since
    )
    .fetch_one(db)
    .await
}

pub async fn insert_reset_token(
    db: impl PgExecutor<'_>,
    user_id: i64,
    hash: &str,
    expires_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)",
        user_id,
        hash,
        expires_at
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Uses up a reset token and returns its user, or `None` when the token is
/// unknown, expired, or already used. The update is the claim, so a token can't
/// be redeemed twice by racing requests.
pub async fn claim_reset_token(tx: &mut PgConnection, hash: &str) -> sqlx::Result<Option<i64>> {
    let user_id: Option<i64> = sqlx::query_scalar!(
        "UPDATE password_reset_tokens SET used_at = NOW()
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > NOW()
         RETURNING user_id",
        hash
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(user_id) = user_id {
        // Any other link sent earlier stops working too.
        sqlx::query!(
        "UPDATE password_reset_tokens SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL",
        user_id
    )
        .execute(&mut *tx)
        .await?;
    }
    Ok(user_id)
}
