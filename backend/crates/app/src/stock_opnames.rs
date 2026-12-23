//! Counting stock: snapshot what the system thinks, enter what's on the shelf,
//! then correct the difference.

use chrono::{DateTime, Local, Utc};
use nexpos_db::{
    CompanyId,
    stock::{self, NewMovement},
    stock_opnames::{self as db, StockOpname, StockOpnameItem},
};
use nexpos_domain::status::{MovementKind, OpnameStatus};
use rust_decimal::Decimal;
use sqlx::{PgConnection, PgPool};

use crate::{Actor, branches};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Stock opname not found")]
    NotFound,
    #[error("Stock opname item not found")]
    ItemNotFound,
    /// One of the lines in a bulk count.
    #[error("Stock opname item not found")]
    UnknownLine,
    #[error("No active products found to snapshot for this branch")]
    NothingToCount,
    #[error("Cannot edit items on a completed or cancelled opname")]
    NotEditable,
    #[error("Stock opname is not in progress")]
    NotInProgress,
    #[error("Only in-progress opnames can be cancelled")]
    NotCancellable,
    #[error(transparent)]
    Branch(#[from] branches::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

type Result<T> = std::result::Result<T, Error>;

pub struct NewOpname<'a> {
    pub branch_id: i64,
    pub notes: Option<&'a str>,
    /// Count only this category.
    pub category_id: Option<i64>,
}

pub struct Count {
    pub item_id: i64,
    pub counted: i64,
    pub notes: Option<String>,
}

/// Starts a count of a branch with a snapshot of its stock. Returns its id.
pub async fn create(db: &PgPool, actor: Actor, new: &NewOpname<'_>) -> Result<i64> {
    let company_id = actor.company_id;
    branches::check_owned(db, company_id, new.branch_id).await?;

    let date = Local::now().format("%Y%m%d").to_string();
    let number = db::next_number(db, company_id, &date).await?;

    // In one transaction, so a refused snapshot leaves no empty opname behind.
    let mut tx = db.begin().await?;
    let id = db::create(
        &mut *tx,
        company_id,
        new.branch_id,
        &number,
        new.notes,
        actor.user_id,
        Utc::now(),
    )
    .await?;
    let taken =
        db::snapshot_items(&mut *tx, id, company_id, new.branch_id, new.category_id).await?;
    if taken == 0 {
        return Err(Error::NothingToCount);
    }
    tx.commit().await?;
    Ok(id)
}

/// Locks the opname, so that what is checked about it still holds when the
/// transaction commits: a count can't change, or be cancelled, once it's completed.
async fn lock(conn: &mut PgConnection, company_id: CompanyId, id: i64) -> Result<StockOpname> {
    db::lock(conn, company_id, id).await?.ok_or(Error::NotFound)
}

async fn save_count(
    conn: &mut PgConnection,
    actor: Actor,
    mut item: StockOpnameItem,
    count: Count,
    now: DateTime<Utc>,
) -> sqlx::Result<StockOpnameItem> {
    let variance = count.counted - i64::from(item.system_stock);
    item.counted_stock = Some(i32::try_from(count.counted).unwrap_or(i32::MAX));
    item.variance_qty = i32::try_from(variance).unwrap_or(i32::MAX);
    item.variance_value = item.unit_cost * Decimal::from(variance);
    item.notes = count.notes;
    item.counted_at = Some(now);
    db::update_item(conn, &item, actor.user_id).await?;
    Ok(item)
}

/// Enters the count of one item.
pub async fn count_item(
    db: &PgPool,
    actor: Actor,
    id: i64,
    count: Count,
) -> Result<StockOpnameItem> {
    let mut tx = db.begin().await?;
    let opname = lock(&mut tx, actor.company_id, id).await?;
    if opname.status != OpnameStatus::InProgress {
        return Err(Error::NotEditable);
    }
    let item = db::item(&mut *tx, id, count.item_id)
        .await?
        .ok_or(Error::ItemNotFound)?;
    let item = save_count(&mut tx, actor, item, count, Utc::now()).await?;
    tx.commit().await?;
    Ok(item)
}

/// Enters many counts, all or none.
pub async fn count_items(db: &PgPool, actor: Actor, id: i64, counts: Vec<Count>) -> Result<()> {
    let mut tx = db.begin().await?;
    let opname = lock(&mut tx, actor.company_id, id).await?;
    if opname.status != OpnameStatus::InProgress {
        return Err(Error::NotEditable);
    }
    let now = Utc::now();
    for count in counts {
        let item = db::item(&mut *tx, id, count.item_id)
            .await?
            .ok_or(Error::UnknownLine)?;
        save_count(&mut tx, actor, item, count, now).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Sets the branch's stock to what was counted. The opname and each stock row are
/// locked: completing twice must not apply the count twice, and a sale during
/// completion must not be lost. Stock is locked in variant order, as in a sale, so
/// the two can't deadlock.
pub async fn complete(db: &PgPool, actor: Actor, id: i64, notes: Option<String>) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut opname = lock(&mut tx, actor.company_id, id).await?;
    if opname.status != OpnameStatus::InProgress {
        return Err(Error::NotInProgress);
    }

    let mut variance_qty = 0;
    let mut variance_value = Decimal::ZERO;
    let mut items = db::items_of(&mut *tx, opname.id).await?;
    items.sort_by_key(|item| item.product_variant_id);
    for item in items {
        let Some(counted) = item.counted_stock else {
            continue;
        };
        let variant_id = item.product_variant_id;
        let (counted, current) = (
            i64::from(counted),
            i64::from(
                stock::lock(&mut tx, variant_id, opname.branch_id)
                    .await?
                    .quantity,
            ),
        );
        if counted != current {
            stock::record_movement(
                &mut *tx,
                &NewMovement {
                    variant_id,
                    branch_id: opname.branch_id,
                    kind: MovementKind::Adjust,
                    quantity: (counted - current).abs(),
                    stock_before: current,
                    stock_after: counted,
                    unit_cost: Some(item.unit_cost),
                    reference_type: Some("stock_opname"),
                    reference_id: Some(opname.id),
                    note: None,
                    created_by: Some(actor.user_id),
                },
            )
            .await?;
            stock::set_quantity(&mut *tx, variant_id, opname.branch_id, counted).await?;
        }
        variance_qty += item.variance_qty;
        variance_value += item.variance_value;
    }

    opname.status = OpnameStatus::Completed;
    opname.completed_by = Some(actor.user_id);
    opname.completed_at = Some(Utc::now());
    opname.total_variance_qty = variance_qty;
    opname.total_variance_value = variance_value;
    if notes.is_some() {
        opname.notes = notes;
    }
    db::update(&mut *tx, &opname).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn cancel(db: &PgPool, company_id: CompanyId, id: i64) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut opname = lock(&mut tx, company_id, id).await?;
    if opname.status != OpnameStatus::InProgress {
        return Err(Error::NotCancellable);
    }
    opname.status = OpnameStatus::Cancelled;
    opname.cancelled_at = Some(Utc::now());
    db::update(&mut *tx, &opname).await?;
    tx.commit().await?;
    Ok(())
}
