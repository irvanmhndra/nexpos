//! Roles and what they allow. Both come from the migrations; a role is a system
//! role (no company) or one of the company's own.

use sqlx::PgExecutor;

use crate::CompanyId;

#[derive(Debug, Clone)]
pub struct Role {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub is_system: bool,
}

impl Role {
    /// The system owner role, which allows everything. A company's own role
    /// coded "owner" is not it.
    pub fn is_owner(&self) -> bool {
        self.is_system && self.code == "owner"
    }
}

/// The permission codes the user's role grants, sorted. Empty without an active role.
pub async fn permissions(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    user_id: i64,
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar!(
        "SELECT p.code FROM users u \
         JOIN roles r ON r.id = u.role_id AND r.is_active \
             AND (r.company_id IS NULL OR r.company_id = u.company_id) \
         JOIN permissions p ON (r.code = 'owner' AND r.company_id IS NULL) \
             OR EXISTS (SELECT 1 FROM role_permissions rp \
                        WHERE rp.role_id = r.id AND rp.permission_id = p.id) \
         WHERE u.id = $1 AND u.company_id = $2 ORDER BY p.code",
        user_id,
        company_id.0
    )
    .fetch_all(db)
    .await
}

/// Whether the user's role grants `permission`. The owner role grants all.
pub async fn user_can(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    user_id: i64,
    permission: &str,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        "SELECT EXISTS ( \
             SELECT 1 FROM users u \
             JOIN roles r ON r.id = u.role_id AND r.is_active \
                 AND (r.company_id IS NULL OR r.company_id = u.company_id) \
             WHERE u.id = $1 AND u.company_id = $2 \
               AND ((r.code = 'owner' AND r.company_id IS NULL) OR EXISTS ( \
                 SELECT 1 FROM role_permissions rp JOIN permissions p ON p.id = rp.permission_id \
                 WHERE rp.role_id = r.id AND p.code = $3))) AS \"can!\"",
        user_id,
        company_id.0,
        permission
    )
    .fetch_one(db)
    .await
}

/// The active roles a user of the company can be given: system roles first.
pub async fn assignable_roles(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
) -> sqlx::Result<Vec<Role>> {
    sqlx::query_as!(
        Role,
        "SELECT id, code, name, is_system FROM roles \
         WHERE (company_id IS NULL OR company_id = $1) AND is_active \
         ORDER BY is_system DESC, id",
        company_id.0
    )
    .fetch_all(db)
    .await
}

/// Active users with the owner role, other than `except`.
pub async fn other_owners(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    except: i64,
) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        "SELECT COUNT(*) AS \"count!\" FROM users u JOIN roles r ON r.id = u.role_id \
         WHERE u.company_id = $1 AND u.id <> $2 AND u.status = 'active' \
           AND r.code = 'owner' AND r.company_id IS NULL",
        company_id.0,
        except
    )
    .fetch_one(db)
    .await
}

/// Makes changes to who owns the company wait for each other until the
/// transaction ends.
pub async fn lock_company(db: impl PgExecutor<'_>, company_id: CompanyId) -> sqlx::Result<()> {
    sqlx::query_scalar!(
        "SELECT id FROM companies WHERE id = $1 FOR NO KEY UPDATE",
        company_id.0
    )
    .fetch_one(db)
    .await?;
    Ok(())
}
