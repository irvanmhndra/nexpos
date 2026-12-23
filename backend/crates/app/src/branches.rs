//! Whether a branch named by a client may be used.

use nexpos_db::{CompanyId, branches as db};
use sqlx::PgExecutor;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Branch not found")]
    NotFound,
    #[error("Branch does not belong to your company")]
    NotYours,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn check_owned(
    db: impl PgExecutor<'_>,
    company_id: CompanyId,
    branch_id: i64,
) -> Result<(), Error> {
    match db::owner(db, branch_id).await? {
        None => Err(Error::NotFound),
        Some(owner) if owner != company_id => Err(Error::NotYours),
        Some(_) => Ok(()),
    }
}
