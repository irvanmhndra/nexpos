//! Use cases against a real database, without HTTP.

#[path = "../../http/tests/common/mod.rs"]
mod common;

use nexpos_app::{
    Actor,
    orders::{self, Item, NewOrder, NewPayment},
    purchase_orders::{self, NewPurchaseOrder, ReceivedItem},
};
use nexpos_db::{auth, orders as orders_db, stock};
use nexpos_domain::status::{FulfillmentType, OrderStatus, PurchaseOrderStatus};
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
    orders::void(&db, company, id, "salah").await.unwrap();
    assert_eq!(on_hand(&db, &shop).await, 10);
    let again = orders::void(&db, company, id, "salah").await;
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
    let foreign = orders::void(&db, other.actor.company_id, id, "x").await;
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

#[tokio::test]
async fn selling_and_voiding_move_stock_once() {
    common::with_database("nexpos_app_orders_it", orders_scenario).await;
}

#[tokio::test]
async fn receiving_in_parts_adds_stock_until_complete() {
    common::with_database("nexpos_app_purchases_it", purchase_scenario).await;
}
