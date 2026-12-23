//! What the server's pool sets on every connection. Reads settings only, so any
//! database will do.

use sqlx::postgres::PgConnectOptions;

#[tokio::test]
async fn connections_have_time_limits_and_the_business_time_zone() {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("skipped: set DATABASE_URL");
        return;
    };
    let options: PgConnectOptions = url.parse().unwrap();
    let db = nexpos_db::connect(options, "Asia/Jakarta");

    let settings: (String, String, String) = sqlx::query_as(
        "SELECT current_setting('statement_timeout'), \
             current_setting('idle_in_transaction_session_timeout'), current_setting('TimeZone')",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        settings,
        ("15s".into(), "25s".into(), "Asia/Jakarta".into())
    );
}
