//! Shared by the integration tests: a throwaway database with the migrations
//! applied, created on the server named by `DATABASE_URL` and dropped afterwards.

use std::future::Future;

use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

async fn migrate(db: &PgPool) {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../backend-go/migrations"
    );
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .expect("migrations directory")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(".up.sql"))
        .collect();
    files.sort();
    for file in files {
        let sql = std::fs::read_to_string(&file).unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(db)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    }
}

/// Runs `scenario` against a fresh, migrated database named `<prefix>_<pid>`.
/// Skips (passes) without `DATABASE_URL`.
pub async fn with_database<F, Fut>(prefix: &str, scenario: F)
where
    F: FnOnce(PgPool) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("skipped: set DATABASE_URL to run {prefix}");
        return;
    };
    let name = format!("{prefix}_{}", std::process::id());
    let server = PgPool::connect(&url).await.expect("connect DATABASE_URL");
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&server)
        .await
        .expect("create the throwaway database");

    let options: PgConnectOptions = url.parse().unwrap();
    let db = PgPoolOptions::new()
        .connect_with(options.database(&name))
        .await
        .unwrap();
    // In a task, so a failed assertion still reaches the cleanup below.
    let outcome = tokio::spawn({
        let db = db.clone();
        async move {
            migrate(&db).await;
            scenario(db).await;
        }
    })
    .await;

    db.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {name} WITH (FORCE)"
    )))
    .execute(&server)
    .await
    .expect("drop the throwaway database");
    if let Err(err) = outcome {
        std::panic::resume_unwind(err.into_panic());
    }
}
