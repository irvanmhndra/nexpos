//! What the signed-in user's role allows. A handler that takes `Can<P>` answers
//! 401 without a valid session, then 403 when the role lacks `P`, before the
//! path id or body is read. One that takes `AuthUser` is open to every role.

use std::marker::PhantomData;

use axum::{extract::FromRequestParts, http::request::Parts};
use nexpos_db::access as db;

use crate::{AppError, AppResult, AppState, extract::AuthUser};

/// A permission code from the `permissions` table.
pub trait Permission: Send + Sync {
    const CODE: &'static str;
}

macro_rules! permissions {
    ($($name:ident = $code:literal),* $(,)?) => {
        $(
            pub struct $name;
            impl Permission for $name {
                const CODE: &'static str = $code;
            }
        )*
    };
}

permissions! {
    BranchesManage = "branches.manage",
    CustomersManage = "customers.manage",
    CustomersDelete = "customers.delete",
    ExpensesManage = "expenses.manage",
    InventoryView = "inventory.view",
    InventoryAdjust = "inventory.adjust",
    OrdersView = "orders.view",
    OrdersCreate = "orders.create",
    OrdersDiscount = "orders.discount",
    OrdersVoid = "orders.void",
    OrdersRefund = "orders.refund",
    ProductsView = "products.view",
    ProductsCreate = "products.create",
    ProductsUpdate = "products.update",
    ProductsDelete = "products.delete",
    PromotionsManage = "promotions.manage",
    PurchasingManage = "purchasing.manage",
    ReportsView = "reports.view",
    SettingsUpdate = "settings.update",
    SettlementsManage = "settlements.manage",
    ShiftsManage = "shifts.manage",
    UsersView = "users.view",
    UsersCreate = "users.create",
    UsersUpdate = "users.update",
    UsersDelete = "users.delete",
}

/// The signed-in user, whose role grants `P`.
pub struct Can<P>(pub AuthUser, pub PhantomData<P>);

impl<P: Permission> FromRequestParts<AppState> for Can<P> {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        require::<P>(state, &user).await?;
        Ok(Self(user, PhantomData))
    }
}

/// For a rule that depends on more than the route.
pub async fn allows<P: Permission>(state: &AppState, user: &AuthUser) -> AppResult<bool> {
    Ok(db::user_can(&state.db, user.company_id, user.user_id, P::CODE).await?)
}

/// What things cost is for who sets their prices.
pub async fn sees_costs(state: &AppState, user: &AuthUser) -> AppResult<bool> {
    allows::<ProductsUpdate>(state, user).await
}

pub async fn require<P: Permission>(state: &AppState, user: &AuthUser) -> AppResult<()> {
    if allows::<P>(state, user).await? {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "You don't have permission to do this".into(),
        ))
    }
}
