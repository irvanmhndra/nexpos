use std::{sync::Arc, time::Duration};

use sqlx::PgPool;

use crate::{mail::Mailer, storage::Storage};

/// Shared by every handler. Cheap to clone: the pool and client are reference-counted.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub auth: AuthConfig,
    /// Cloudflare R2, when configured. Without it uploads are refused.
    pub storage: Option<Arc<Storage>>,
    pub mail: Mailer,
    /// Where the web app lives (`APP_URL`), for links in emails.
    pub app_url: String,
}

impl AppState {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            auth: AuthConfig::default(),
            storage: None,
            mail: Mailer::default(),
            app_url: "http://localhost:5173".into(),
        }
    }

    pub fn with_mailer(mut self, mail: Mailer) -> Self {
        self.mail = mail;
        self
    }

    pub fn with_app_url(mut self, url: impl Into<String>) -> Self {
        self.app_url = url.into().trim_end_matches('/').to_owned();
        self
    }

    pub fn with_auth(mut self, auth: AuthConfig) -> Self {
        self.auth = auth;
        self
    }

    pub fn with_storage(mut self, storage: Storage) -> Self {
        self.storage = Some(Arc::new(storage));
        self
    }
}

/// Session lifetimes. Same env and defaults as the Go API
/// (`JWT_ACCESS_EXPIRES_HOURS`=2, `JWT_REFRESH_EXPIRES_DAYS`=7).
#[derive(Clone, Copy, Debug)]
pub struct AuthConfig {
    pub access_ttl: Duration,
    pub refresh_ttl: Duration,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            access_ttl: Duration::from_secs(2 * 3600),
            refresh_ttl: Duration::from_secs(7 * 24 * 3600),
        }
    }
}
