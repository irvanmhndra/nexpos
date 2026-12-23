//! Use cases against a real database, without HTTP.

#[path = "../../http/tests/common/mod.rs"]
mod common;

use std::time::Duration;

use nexpos_app::{
    Actor,
    orders::{self, Item, NewOrder, NewPayment},
    purchase_orders::{self, NewPurchaseOrder, ReceivedItem},
    stock_opnames::{self, Count, NewOpname},
};
use nexpos_db::{auth, orders as orders_db, stock, stock_opnames as opnames_db};
use nexpos_domain::status::{FulfillmentType, OpnameStatus, OrderStatus, PurchaseOrderStatus};
use rust_decimal::Decimal;
use sqlx::PgPool;

struct Shop {
    actor: Actor,
    variant_id: i64,
    supplier_id: i64,
}

/// A company with one product, ten in stock.
async fn shop(db: &PgPool, code: &str) -> Shop {
    let company = auth::create_company(db, code, code).await.unwrap();
    let branch = auth::create_branch(db, company.id, "HQ", "HQ")
        .await
        .unwrap();
    let id = |sql: &'static str| sqlx::query_scalar::<_, i64>(sql).bind(company.id);
    let user_id = id(
        "INSERT INTO users (company_id, email, password_hash, name) \
         VALUES ($1, 'u' || $1 || '@example.com', 'x', 'U') RETURNING id",
    )
    .fetch_one(db)
    .await
    .unwrap();
    let supplier_id = id("INSERT INTO suppliers (company_id, code, name) \
         VALUES ($1, 'S', 'S') RETURNING id")
    .fetch_one(db)
    .await
    .unwrap();
    let product_id = id("INSERT INTO products (company_id, name) VALUES ($1, 'Kaos') RETURNING id")
        .fetch_one(db)
        .await
        .unwrap();
    let variant_id: i64 = sqlx::query_scalar(
        "INSERT INTO product_variants (product_id, sku, name, price, standard_cost) \
         VALUES ($1, $2, 'L', 1000, 600) RETURNING id",
    )
    .bind(product_id)
    .bind(code)
    .fetch_one(db)
    .await
    .unwrap();
    stock::set_min_quantity(db, variant_id, branch.id, 0)
        .await
        .unwrap();
    stock::set_quantity(db, variant_id, branch.id, 10)
        .await
        .unwrap();
    Shop {
        actor: Actor {
            company_id: company.id,
            branch_id: branch.id,
            user_id,
        },
        variant_id,
        supplier_id,
    }
}

async fn on_hand(db: &PgPool, shop: &Shop) -> i32 {
    stock::on_hand(db, shop.variant_id, shop.actor.branch_id)
        .await
        .unwrap()
}

fn sale<'a>(items: &'a [Item], payments: &'a [NewPayment<'a>]) -> NewOrder<'a> {
    NewOrder {
        customer_id: None,
        fulfillment_type: FulfillmentType::Counter,
        shipping_address: None,
        items,
        payments,
        notes: None,
        offline_id: None,
        promo_code: None,
    }
}

async fn orders_scenario(db: PgPool) {
    let shop = shop(&db, "A").await;
    let other = self::shop(&db, "B").await;
    let company = shop.actor.company_id;
    let item = |variant_id, quantity| Item {
        variant_id,
        quantity,
        discount: Decimal::ZERO,
    };
    let cash = |amount: i64| NewPayment {
        method: "cash",
        amount: Decimal::from(amount),
        reference_no: None,
    };

    // Paid in full at the counter: completed, and out of stock at once.
    let id = orders::create(
        &db,
        shop.actor,
        &sale(&[item(shop.variant_id, 3)], &[cash(3000)]),
    )
    .await
    .unwrap();
    let order = orders_db::get(&db, company, id).await.unwrap().unwrap();
    assert_eq!(order.status, OrderStatus::Completed);
    assert_eq!(on_hand(&db, &shop).await, 7);

    // Voiding puts it back; doing it twice doesn't.
    orders::void(&db, shop.actor.into(), id, "salah")
        .await
        .unwrap();
    assert_eq!(on_hand(&db, &shop).await, 10);
    let again = orders::void(&db, shop.actor.into(), id, "salah").await;
    assert!(matches!(again, Err(orders::Error::NotVoidable)));
    assert_eq!(on_hand(&db, &shop).await, 10);

    let too_many = orders::create(&db, shop.actor, &sale(&[item(shop.variant_id, 11)], &[])).await;
    assert!(matches!(
        too_many,
        Err(orders::Error::OutOfStock {
            available: 10,
            requested: 11,
            ..
        })
    ));

    // Another company's product and order don't exist here.
    let foreign = orders::create(&db, shop.actor, &sale(&[item(other.variant_id, 1)], &[])).await;
    assert!(matches!(foreign, Err(orders::Error::VariantNotFound)));
    let foreign = orders::void(&db, other.actor.into(), id, "x").await;
    assert!(matches!(foreign, Err(orders::Error::NotFound)));
}

async fn purchase_scenario(db: PgPool) {
    let shop = shop(&db, "A").await;
    let created = purchase_orders::create(
        &db,
        shop.actor,
        &NewPurchaseOrder {
            supplier_id: shop.supplier_id,
            notes: None,
            items: &[purchase_orders::Item {
                variant_id: Some(shop.variant_id),
                sku: "A",
                variant_name: "L",
                quantity: 5,
                unit_cost: Decimal::from(700),
            }],
        },
    )
    .await
    .unwrap();
    let receive = |quantity| {
        let line = ReceivedItem {
            item_id: created.items[0].id,
            quantity,
        };
        let db = db.clone();
        async move {
            purchase_orders::receive(&db, shop.actor.company_id, created.order.id, &[line]).await
        }
    };

    let partial = receive(2).await.unwrap();
    assert_eq!(partial.order.status, PurchaseOrderStatus::Partial);
    let full = receive(3).await.unwrap();
    assert_eq!(full.order.status, PurchaseOrderStatus::Received);
    assert_eq!(on_hand(&db, &shop).await, 15);
    assert!(matches!(
        receive(1).await,
        Err(purchase_orders::Error::NotReceivable)
    ));
}

/// Someone completes a count while someone else is still changing it: whoever
/// comes second must see that it's over.
async fn opname_race_scenario(db: PgPool) {
    let shop = shop(&db, "A").await;
    let company = shop.actor.company_id;
    let id = stock_opnames::create(
        &db,
        shop.actor,
        &NewOpname {
            branch_id: shop.actor.branch_id,
            notes: None,
            category_id: None,
        },
    )
    .await
    .unwrap();
    let item_id = opnames_db::items_of(&db, id).await.unwrap()[0].id;
    let count = |counted| Count {
        item_id,
        counted,
        notes: None,
    };
    stock_opnames::count_item(&db, shop.actor, id, count(8))
        .await
        .unwrap();

    // Completing has the row locked and isn't committed yet.
    let mut completing = db.begin().await.unwrap();
    let mut opname = opnames_db::lock(&mut *completing, company, id)
        .await
        .unwrap()
        .unwrap();
    opname.status = OpnameStatus::Completed;
    opnames_db::update(&mut *completing, &opname).await.unwrap();

    let (cancel_db, count_db, bulk_db) = (db.clone(), db.clone(), db.clone());
    let (one, many) = (count(1), vec![count(2)]);
    let cancel = tokio::spawn(async move { stock_opnames::cancel(&cancel_db, company, id).await });
    let one =
        tokio::spawn(
            async move { stock_opnames::count_item(&count_db, shop.actor, id, one).await },
        );
    let many =
        tokio::spawn(
            async move { stock_opnames::count_items(&bulk_db, shop.actor, id, many).await },
        );
    tokio::time::sleep(Duration::from_millis(300)).await;
    completing.commit().await.unwrap();

    let cancelled = cancel.await.unwrap();
    assert!(
        matches!(cancelled, Err(stock_opnames::Error::NotCancellable)),
        "{cancelled:?}"
    );
    let counted = one.await.unwrap();
    assert!(
        matches!(counted, Err(stock_opnames::Error::NotEditable)),
        "{counted:?}"
    );
    let counted = many.await.unwrap();
    assert!(
        matches!(counted, Err(stock_opnames::Error::NotEditable)),
        "{counted:?}"
    );
    let item = opnames_db::item(&db, id, item_id).await.unwrap().unwrap();
    assert_eq!(item.counted_stock, Some(8));
}

/// A second variant of the shop's product. Its id is higher, and its name sorts
/// before the first one's.
async fn second_variant(db: &PgPool, shop: &Shop) -> i64 {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO product_variants (product_id, sku, name, price, standard_cost) \
         SELECT product_id, 'A-2', 'A', 1000, 600 FROM product_variants WHERE id = $1 RETURNING id",
    )
    .bind(shop.variant_id)
    .fetch_one(db)
    .await
    .unwrap();
    assert!(id > shop.variant_id);
    id
}

/// Runs `work` against a sale of both variants, which locks the lower id first.
/// Work that locks them the other way round makes Postgres kill one of the two.
async fn beside_a_sale<T: Send + 'static>(
    db: &PgPool,
    shop: &Shop,
    second: i64,
    work: impl Future<Output = T> + Send + 'static,
) -> T {
    let mut sale = db.begin().await.unwrap();
    stock::lock(&mut sale, shop.variant_id, shop.actor.branch_id)
        .await
        .unwrap();
    let work = tokio::spawn(work);
    tokio::time::sleep(Duration::from_millis(300)).await;
    stock::lock(&mut sale, second, shop.actor.branch_id)
        .await
        .expect("the sale is not a deadlock victim");
    sale.commit().await.unwrap();
    work.await.unwrap()
}

async fn receive_beside_sale_scenario(db: PgPool) {
    let shop = shop(&db, "A").await;
    let second = second_variant(&db, &shop).await;
    let item = |variant_id| purchase_orders::Item {
        variant_id: Some(variant_id),
        sku: "A",
        variant_name: "L",
        quantity: 5,
        unit_cost: Decimal::from(700),
    };
    let created = purchase_orders::create(
        &db,
        shop.actor,
        &NewPurchaseOrder {
            supplier_id: shop.supplier_id,
            notes: None,
            items: &[item(second), item(shop.variant_id)],
        },
    )
    .await
    .unwrap();
    let lines: Vec<_> = created
        .items
        .iter()
        .map(|i| ReceivedItem {
            item_id: i.id,
            quantity: 5,
        })
        .collect();

    let (pool, company, id) = (db.clone(), shop.actor.company_id, created.order.id);
    let received = beside_a_sale(&db, &shop, second, async move {
        purchase_orders::receive(&pool, company, id, &lines).await
    })
    .await
    .unwrap();
    assert_eq!(received.order.status, PurchaseOrderStatus::Received);
    assert_eq!(on_hand(&db, &shop).await, 15);
}

async fn opname_beside_sale_scenario(db: PgPool) {
    let shop = shop(&db, "A").await;
    let second = second_variant(&db, &shop).await;
    let actor = shop.actor;
    let new = NewOpname {
        branch_id: actor.branch_id,
        notes: None,
        category_id: None,
    };
    let id = stock_opnames::create(&db, actor, &new).await.unwrap();
    let items = opnames_db::items_of(&db, id).await.unwrap();
    assert_eq!(items.len(), 2);
    let counts = items
        .iter()
        .map(|i| Count {
            item_id: i.id,
            counted: 4,
            notes: None,
        })
        .collect();
    stock_opnames::count_items(&db, actor, id, counts)
        .await
        .unwrap();

    let pool = db.clone();
    beside_a_sale(&db, &shop, second, async move {
        stock_opnames::complete(&pool, actor, id, None).await
    })
    .await
    .unwrap();
    assert_eq!(on_hand(&db, &shop).await, 4);
}

#[tokio::test]
async fn receiving_goods_does_not_deadlock_with_a_sale() {
    common::with_database("nexpos_app_receive_lock_it", receive_beside_sale_scenario).await;
}

#[tokio::test]
async fn completing_a_count_does_not_deadlock_with_a_sale() {
    common::with_database("nexpos_app_opname_lock_it", opname_beside_sale_scenario).await;
}

#[tokio::test]
async fn selling_and_voiding_move_stock_once() {
    common::with_database("nexpos_app_orders_it", orders_scenario).await;
}

#[tokio::test]
async fn receiving_in_parts_adds_stock_until_complete() {
    common::with_database("nexpos_app_purchases_it", purchase_scenario).await;
}

#[tokio::test]
async fn a_completed_count_cannot_be_changed_by_a_request_already_running() {
    common::with_database("nexpos_app_opname_it", opname_race_scenario).await;
}
