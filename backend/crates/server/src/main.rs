//! nexpos Rust API server: config, database pool, tracing, graceful shutdown.

use std::{env, net::SocketAddr, str::FromStr, time::Duration};

use anyhow::Context;
use nexpos_http::{
    AppState, AuthConfig,
    mail::{Mailer, SmtpConfig},
    storage::{Storage, StorageConfig},
};
use sqlx::{
    Executor,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

/// Reads the same `POSTGRES_*` variables as the Go API, so both can share one
/// `.env` on the server. `SERVER_PORT` defaults to 8090 (Go uses 8080).
struct Config {
    port: u16,
    production: bool,
    db: PgConnectOptions,
    auth: AuthConfig,
    /// The database's TimeZone (`DB_TIMEZONE`, IANA name, default UTC). Go shows
    /// timestamps in it, so Rust does too.
    timezone: chrono_tz::Tz,
    /// Cloudflare R2 (`R2_*`, same variables as Go); uploads are off without it.
    storage: Option<StorageConfig>,
    /// `SMTP_*` + `MAIL_FROM`; emails only go to the log without `SMTP_HOST`.
    smtp: Option<SmtpConfig>,
    /// The web app's address, for links in emails (`APP_URL`).
    app_url: String,
    /// `TRUST_PROXY=true` behind nginx: the client address is `X-Real-IP`.
    trust_proxy: bool,
}

impl Config {
    fn from_env() -> anyhow::Result<Self> {
        let var = |key: &str, default: &str| {
            env::var(key)
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or(default.into())
        };

        let port = var("SERVER_PORT", "8090")
            .parse()
            .context("SERVER_PORT must be a port number")?;
        let db = PgConnectOptions::new()
            .host(&var("POSTGRES_HOST", "localhost"))
            .port(
                var("POSTGRES_PORT", "5432")
                    .parse()
                    .context("POSTGRES_PORT must be a port number")?,
            )
            .username(&var("POSTGRES_USER", "pos_user"))
            .password(&var("POSTGRES_PASSWORD", ""))
            .database(&var("POSTGRES_DB", "pos_db"))
            .ssl_mode(
                PgSslMode::from_str(&var("POSTGRES_SSLMODE", "disable"))
                    .context("invalid POSTGRES_SSLMODE")?,
            );

        let hours = |key: &str, default: &str| -> anyhow::Result<Duration> {
            let n: u64 = var(key, default)
                .parse()
                .with_context(|| format!("{key} must be a number"))?;
            Ok(Duration::from_secs(n * 3600))
        };
        let auth = AuthConfig {
            access_ttl: hours("JWT_ACCESS_EXPIRES_HOURS", "2")?,
            refresh_ttl: hours("JWT_REFRESH_EXPIRES_DAYS", "7")? * 24,
        };

        Ok(Self {
            port,
            production: var("SERVER_ENV", "development") == "production",
            db,
            auth,
            storage: StorageConfig::complete(
                var("R2_BUCKET", ""),
                var("R2_ENDPOINT", ""),
                var("R2_ACCESS_KEY_ID", ""),
                var("R2_SECRET_ACCESS_KEY", ""),
                var("R2_PUBLIC_BASE_URL", ""),
            ),
            smtp: match var("SMTP_HOST", "") {
                host if host.is_empty() => None,
                host => Some(SmtpConfig {
                    host,
                    port: var("SMTP_PORT", "587")
                        .parse()
                        .context("SMTP_PORT must be a port number")?,
                    username: var("SMTP_USERNAME", ""),
                    password: var("SMTP_PASSWORD", ""),
                    from: var("MAIL_FROM", "NexPOS <noreply@localhost>"),
                }),
            },
            app_url: var("APP_URL", "http://localhost:5173"),
            trust_proxy: var("TRUST_PROXY", "false") == "true",
            timezone: var("DB_TIMEZONE", "UTC")
                .parse()
                .map_err(|e| anyhow::anyhow!("invalid DB_TIMEZONE: {e}"))?,
        })
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    nexpos_http::time::set_zone(config.timezone);
    nexpos_http::extract::set_trust_proxy(config.trust_proxy);

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info"));
    if config.production {
        tracing_subscriber::fmt()
            .json()
            .with_env_filter(filter)
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }

    // Lazy: the server starts even while Postgres is down, and /health reports
    // it, instead of crash-looping like the Go API does on a failed connect.
    //
    // sqlx starts every session in UTC; Go's sessions use the database's TimeZone.
    // SQL such as `DATE(created_at)` depends on it, so match Go.
    let session_zone = format!("SET TIME ZONE '{}'", config.timezone.name());
    let db = PgPoolOptions::new()
        .max_connections(25)
        .acquire_timeout(Duration::from_secs(5))
        .max_lifetime(Duration::from_secs(5 * 60))
        .after_connect(move |conn, _| {
            let sql = session_zone.clone();
            Box::pin(async move { conn.execute(sqlx::AssertSqlSafe(sql)).await.map(|_| ()) })
        })
        .connect_lazy_with(config.db);

    let listener = TcpListener::bind(("0.0.0.0", config.port)).await?;
    tracing::info!(port = config.port, "nexpos-server listening");

    let mut state = AppState::new(db.clone())
        .with_auth(config.auth)
        .with_app_url(config.app_url);
    match config.smtp {
        Some(smtp) => state = state.with_mailer(Mailer::smtp(smtp)?),
        None => tracing::warn!("SMTP_HOST is not set; emails are logged, not sent"),
    }

    // The first platform admin, so the panel can be signed in to at all. In the
    // background: the database may still be starting.
    if let (Ok(email), Ok(password)) = (
        env::var("PLATFORM_ADMIN_EMAIL"),
        env::var("PLATFORM_ADMIN_PASSWORD"),
    ) && !email.is_empty()
        && !password.is_empty()
    {
        let db = db.clone();
        tokio::spawn(async move {
            match nexpos_http::platform::ensure_admin(&db, &email, &password).await {
                Ok(true) => tracing::info!(%email, "created the first platform admin"),
                Ok(false) => {}
                Err(err) => tracing::warn!(error = ?err, "could not create the platform admin"),
            }
        });
    }
    if let Some(storage) = config.storage {
        state = state.with_storage(Storage::new(storage)?);
    }

    // Connect info gives handlers the peer address, stored on sessions like Go does.
    let app = nexpos_http::app(state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    db.close().await;
    tracing::info!("server exited gracefully");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
