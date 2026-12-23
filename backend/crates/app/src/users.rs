//! The people who work in a company, and who may change whom.
//!
//! Only an owner hands out the owner role or touches an owner's account, and a
//! company always keeps at least one active owner.

use nexpos_db::{
    access::{self, Role},
    auth, is_still_referenced,
    users::{self as db, UserRow},
};
use sqlx::{PgConnection, PgPool};

use crate::{Caller, branches};

/// The role of a user created without one.
const DEFAULT_ROLE: &str = "staff";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("user")]
    NotFound,
    #[error("Role not found")]
    RoleNotFound,
    #[error("Only an owner can assign the owner role")]
    AssignOwner,
    #[error("Only an owner can change an owner")]
    ChangeOwner,
    #[error("The company needs at least one active owner")]
    LastOwner,
    #[error("This user has recorded sales or shifts. Deactivate the account instead.")]
    HasHistory,
    #[error("email already exists")]
    EmailTaken,
    #[error(transparent)]
    Branch(#[from] branches::Error),
    #[error(transparent)]
    Database(sqlx::Error),
}

impl From<sqlx::Error> for Error {
    fn from(err: sqlx::Error) -> Self {
        match err.as_database_error() {
            // Two requests racing for one email: the unique index decides.
            Some(e) if e.is_unique_violation() => Self::EmailTaken,
            _ => Self::Database(err),
        }
    }
}

pub struct NewUser<'a> {
    pub role_id: Option<i64>,
    pub email: &'a str,
    pub password_hash: &'a str,
    pub name: &'a str,
    /// Where they work, the first being where they start; empty for everywhere.
    pub branch_ids: &'a [i64],
}

/// What to change; `None` leaves it as it is.
#[derive(Default)]
pub struct UserChanges<'a> {
    pub role_id: Option<i64>,
    pub email: Option<&'a str>,
    pub name: Option<&'a str>,
    pub branch_ids: Option<&'a [i64]>,
}

/// The roles of the company, and which of them the caller has.
struct Roles {
    all: Vec<Role>,
    caller_is_owner: bool,
}

impl Roles {
    async fn load(tx: &mut PgConnection, caller: Caller) -> Result<Self, Error> {
        let all = access::assignable_roles(&mut *tx, caller.company_id).await?;
        let caller = db::get(&mut *tx, caller.company_id, caller.user_id).await?;
        let caller_is_owner = caller.is_some_and(|u| holds_owner(&all, u.role_id));
        Ok(Self {
            all,
            caller_is_owner,
        })
    }

    /// The role the caller wants to give someone.
    fn to_assign(&self, wanted: impl Fn(&Role) -> bool) -> Result<&Role, Error> {
        let role = self
            .all
            .iter()
            .find(|r| wanted(r))
            .ok_or(Error::RoleNotFound)?;
        if role.is_owner() && !self.caller_is_owner {
            return Err(Error::AssignOwner);
        }
        Ok(role)
    }

    fn is_owner(&self, user: &UserRow) -> bool {
        holds_owner(&self.all, user.role_id)
    }

    fn check_may_change(&self, user: &UserRow) -> Result<(), Error> {
        if self.is_owner(user) && !self.caller_is_owner {
            return Err(Error::ChangeOwner);
        }
        Ok(())
    }
}

fn holds_owner(roles: &[Role], role_id: Option<i64>) -> bool {
    roles.iter().any(|r| Some(r.id) == role_id && r.is_owner())
}

/// `user` is about to stop being an active owner.
async fn keep_an_owner(tx: &mut PgConnection, roles: &Roles, user: &UserRow) -> Result<(), Error> {
    if roles.is_owner(user)
        && user.status == "active"
        && access::other_owners(&mut *tx, user.company_id, user.id).await? == 0
    {
        return Err(Error::LastOwner);
    }
    Ok(())
}

async fn find(tx: &mut PgConnection, caller: Caller, id: i64) -> Result<UserRow, Error> {
    db::get(tx, caller.company_id, id)
        .await?
        .ok_or(Error::NotFound)
}

async fn set_branches(
    tx: &mut PgConnection,
    caller: Caller,
    user: &mut UserRow,
    branch_ids: &[i64],
) -> Result<(), Error> {
    // A branch named twice is one branch.
    let mut wanted: Vec<i64> = Vec::with_capacity(branch_ids.len());
    for &id in branch_ids {
        if !wanted.contains(&id) {
            branches::check_owned(&mut *tx, caller.company_id, id).await?;
            wanted.push(id);
        }
    }
    db::set_branches(tx, user.id, &wanted).await?;
    user.all_branches = wanted.is_empty();
    user.branch_ids = wanted;
    Ok(())
}

pub async fn create(db: &PgPool, caller: Caller, new: &NewUser<'_>) -> Result<UserRow, Error> {
    let mut tx = db.begin().await?;
    let roles = Roles::load(&mut tx, caller).await?;
    let role = roles.to_assign(|r| match new.role_id {
        Some(id) => r.id == id,
        None => r.is_system && r.code == DEFAULT_ROLE,
    })?;
    if db::email_taken(&mut *tx, new.email, 0).await? {
        return Err(Error::EmailTaken);
    }
    let mut user = db::create(
        &mut *tx,
        caller.company_id,
        role.id,
        new.email,
        new.password_hash,
        new.name,
    )
    .await?;
    if !new.branch_ids.is_empty() {
        set_branches(&mut tx, caller, &mut user, new.branch_ids).await?;
    }
    tx.commit().await?;
    Ok(user)
}

/// The user as changed, still with the `updated_at` from before.
pub async fn update(
    db: &PgPool,
    caller: Caller,
    id: i64,
    changes: &UserChanges<'_>,
) -> Result<UserRow, Error> {
    let mut tx = db.begin().await?;
    access::lock_company(&mut *tx, caller.company_id).await?;
    let mut user = find(&mut tx, caller, id).await?;
    let roles = Roles::load(&mut tx, caller).await?;
    roles.check_may_change(&user)?;

    if let Some(role_id) = changes.role_id
        && Some(role_id) != user.role_id
    {
        let role = roles.to_assign(|r| r.id == role_id)?;
        keep_an_owner(&mut tx, &roles, &user).await?;
        user.role_id = Some(role.id);
    }
    if let Some(email) = changes.email
        && email != user.email
    {
        if db::email_taken(&mut *tx, email, id).await? {
            return Err(Error::EmailTaken);
        }
        user.email = email.to_owned();
    }
    if let Some(name) = changes.name {
        user.name = name.to_owned();
    }
    db::update(
        &mut *tx,
        caller.company_id,
        id,
        user.role_id,
        &user.email,
        &user.name,
    )
    .await?;
    if let Some(branch_ids) = changes.branch_ids {
        set_branches(&mut tx, caller, &mut user, branch_ids).await?;
    }
    tx.commit().await?;
    Ok(user)
}

/// Lets the user sign in again, or signs them out everywhere and keeps them out.
pub async fn set_active(db: &PgPool, caller: Caller, id: i64, active: bool) -> Result<(), Error> {
    let mut tx = db.begin().await?;
    access::lock_company(&mut *tx, caller.company_id).await?;
    let user = find(&mut tx, caller, id).await?;
    let roles = Roles::load(&mut tx, caller).await?;
    roles.check_may_change(&user)?;
    if !active {
        keep_an_owner(&mut tx, &roles, &user).await?;
        auth::revoke_user_sessions(&mut *tx, id, None).await?;
    }
    let status = if active { "active" } else { "inactive" };
    db::update_status(&mut *tx, caller.company_id, id, status).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn delete(db: &PgPool, caller: Caller, id: i64) -> Result<(), Error> {
    let mut tx = db.begin().await?;
    access::lock_company(&mut *tx, caller.company_id).await?;
    let user = find(&mut tx, caller, id).await?;
    let roles = Roles::load(&mut tx, caller).await?;
    roles.check_may_change(&user)?;
    keep_an_owner(&mut tx, &roles, &user).await?;
    db::delete(&mut *tx, caller.company_id, id)
        .await
        .map_err(|err| {
            if is_still_referenced(&err) {
                Error::HasHistory
            } else {
                err.into()
            }
        })?;
    tx.commit().await?;
    Ok(())
}
