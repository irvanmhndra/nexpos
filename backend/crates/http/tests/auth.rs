//! Sign-in throttling, password recovery, and password change, end to end
//! against a real database, with emails caught in memory.
//!
//! Needs `DATABASE_URL` (see `common`).

use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use nexpos_http::{
    AppState,
    mail::{Email, Mailer},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

mod common;

const PASSWORD: &str = "tenant-password";
const OWNER: &str = "owner@toko.test";

struct Client {
    app: Router,
    outbox: Arc<Mutex<Vec<Email>>>,
}

impl Client {
    /// A request from `ip` (sent as `X-Real-IP`, as nginx does).
    async fn call(
        &self,
        method: Method,
        path: &str,
        token: &str,
        ip: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header("x-real-ip", ip);
        if !token.is_empty() {
            req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let req = match body {
            Some(body) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn post(&self, path: &str, token: &str, ip: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::POST, path, token, ip, Some(body)).await
    }

    async fn login(&self, email: &str, password: &str, ip: &str) -> (StatusCode, Value) {
        self.post(
            "/api/v1/auth/login",
            "",
            ip,
            json!({ "email": email, "password": password }),
        )
        .await
    }

    async fn token(&self, email: &str, password: &str) -> String {
        let (status, body) = self.login(email, password, "10.9.9.9").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["data"]["access_token"].as_str().unwrap().to_owned()
    }

    /// Whether a token still opens an authenticated endpoint.
    async fn works(&self, token: &str) -> bool {
        let (status, _) = self
            .call(Method::GET, "/api/v1/branches", token, "10.9.9.9", None)
            .await;
        status == StatusCode::OK
    }

    async fn forgot(&self, email: &str) -> (StatusCode, Value) {
        self.post(
            "/api/v1/auth/forgot-password",
            "",
            "10.0.0.5",
            json!({ "email": email }),
        )
        .await
    }

    async fn reset(&self, token: &str, password: &str) -> (StatusCode, Value) {
        self.post(
            "/api/v1/auth/reset-password",
            "",
            "10.0.0.5",
            json!({ "token": token, "password": password }),
        )
        .await
    }

    async fn change(&self, token: &str, current: &str, new: &str) -> (StatusCode, Value) {
        self.post(
            "/api/v1/auth/change-password",
            token,
            "10.0.2.1",
            json!({ "current_password": current, "new_password": new }),
        )
        .await
    }

    fn emails(&self) -> Vec<Email> {
        self.outbox.lock().unwrap().clone()
    }

    fn emails_with_subject(&self, subject: &str) -> Vec<Email> {
        self.emails()
            .into_iter()
            .filter(|e| e.subject == subject)
            .collect()
    }
}

const RESET_SUBJECT: &str = "Atur ulang kata sandi NexPOS";
const CHANGED_SUBJECT: &str = "Kata sandi NexPOS kamu sudah diganti";

fn reset_token(email: &Email) -> String {
    let (_, rest) = email
        .text
        .split_once("https://app.test/reset-password?token=")
        .expect("reset link in the email");
    rest.split_whitespace().next().unwrap().to_owned()
}

fn code(body: &Value) -> &str {
    body["error_code"].as_str().unwrap_or_default()
}

async fn scenario(db: PgPool) {
    nexpos_http::extract::set_trust_proxy(true);
    let (mailer, outbox) = Mailer::memory();
    let state = AppState::new(db.clone())
        .with_mailer(mailer)
        .with_app_url("https://app.test/");
    let c = Client {
        app: nexpos_http::app(state),
        outbox,
    };

    // ---- Registering sends a welcome email ----
    let (status, body) = c
        .post(
            "/api/v1/auth/register",
            "",
            "10.0.0.1",
            json!({ "name": "Budi", "email": OWNER, "password": PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let welcome = c.emails_with_subject("Selamat datang di NexPOS");
    assert_eq!(welcome.len(), 1);
    assert_eq!(welcome[0].to, OWNER);
    assert!(welcome[0].html.contains("https://app.test"));

    // ---- Throttling: per account and address ----
    for _ in 0..5 {
        let (status, body) = c.login(OWNER, "wrong-password", "10.0.0.1").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    }
    // Even the right password is refused now, and case doesn't get around it.
    let (status, body) = c.login(OWNER, PASSWORD, "10.0.0.1").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(code(&body), "TOO_MANY_ATTEMPTS");
    let (status, _) = c.login("Owner@Toko.test", PASSWORD, "10.0.0.1").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    // The owner on another device is not locked out by someone else's guessing.
    let (status, body) = c.login(OWNER, PASSWORD, "10.0.0.2").await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // A good sign-in wipes that address's failures for the account.
    for _ in 0..4 {
        c.login(OWNER, "wrong-password", "10.0.0.3").await;
    }
    assert_eq!(c.login(OWNER, PASSWORD, "10.0.0.3").await.0, StatusCode::OK);
    for _ in 0..4 {
        let (status, _) = c.login(OWNER, "wrong-password", "10.0.0.3").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    // Spraying many accounts from one address trips the address limit.
    for i in 0..30 {
        let (status, _) = c
            .login(&format!("nobody{i}@toko.test"), PASSWORD, "10.0.0.4")
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(
        c.login(OWNER, PASSWORD, "10.0.0.4").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );

    // ---- Forgot password ----
    // Unknown address: the same answer, and nothing is sent.
    let (status, unknown) = c.forgot("ghost@toko.test").await;
    assert_eq!(status, StatusCode::OK, "{unknown}");
    assert!(c.emails_with_subject(RESET_SUBJECT).is_empty());
    let (status, known) = c.forgot(OWNER).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unknown["message"], known["message"]);
    assert_eq!(
        c.forgot("not-an-email").await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // At most three links an hour.
    for _ in 0..3 {
        assert_eq!(c.forgot(OWNER).await.0, StatusCode::OK);
    }
    let resets = c.emails_with_subject(RESET_SUBJECT);
    assert_eq!(resets.len(), 3);
    assert!(resets.iter().all(|e| e.to == OWNER));
    let first = reset_token(&resets[0]);
    let last = reset_token(&resets[2]);
    // Only the hash is stored.
    let stored: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM password_reset_tokens WHERE token_hash = $1")
            .bind(&last)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(stored, 0);

    // ---- Reset password ----
    let before = c.token(OWNER, PASSWORD).await;
    let (status, body) = c.reset("made-up", "new-password-1").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(code(&body), "INVALID_RESET_TOKEN");
    let (status, _) = c.reset(&last, "short").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, body) = c.reset(&last, "new-password-1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(c.emails_with_subject(CHANGED_SUBJECT).len(), 1);
    // Signed out everywhere; the old password is gone, the new one works.
    assert!(!c.works(&before).await);
    assert_eq!(
        c.login(OWNER, PASSWORD, "10.0.1.1").await.0,
        StatusCode::UNAUTHORIZED
    );
    let (status, _) = c.login(OWNER, "new-password-1", "10.0.1.1").await;
    assert_eq!(status, StatusCode::OK);
    // A link works once, and using one voids the others sent before it.
    assert_eq!(
        code(&c.reset(&last, "new-password-2").await.1),
        "INVALID_RESET_TOKEN"
    );
    assert_eq!(
        code(&c.reset(&first, "new-password-2").await.1),
        "INVALID_RESET_TOKEN"
    );

    // An expired link is refused.
    sqlx::query("DELETE FROM password_reset_tokens")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM login_attempts")
        .execute(&db)
        .await
        .unwrap();
    c.forgot(OWNER).await;
    let expired = reset_token(c.emails_with_subject(RESET_SUBJECT).last().unwrap());
    sqlx::query("UPDATE password_reset_tokens SET expires_at = NOW() - INTERVAL '1 minute'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        code(&c.reset(&expired, "new-password-2").await.1),
        "INVALID_RESET_TOKEN"
    );

    // An inactive user gets no link.
    let sent = c.emails_with_subject(RESET_SUBJECT).len();
    sqlx::query("DELETE FROM password_reset_tokens")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET status = 'inactive' WHERE email = $1")
        .bind(OWNER)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(c.forgot(OWNER).await.0, StatusCode::OK);
    assert_eq!(c.emails_with_subject(RESET_SUBJECT).len(), sent);
    sqlx::query("UPDATE users SET status = 'active' WHERE email = $1")
        .bind(OWNER)
        .execute(&db)
        .await
        .unwrap();

    // ---- Change password ----
    let this_device = c.token(OWNER, "new-password-1").await;
    let other_device = c.token(OWNER, "new-password-1").await;
    assert_eq!(
        c.change("", "new-password-1", "new-password-3").await.0,
        StatusCode::UNAUTHORIZED
    );
    let (status, body) = c.change(&this_device, "wrong", "new-password-3").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(code(&body), "INVALID_CURRENT_PASSWORD");
    let (status, _) = c.change(&this_device, "new-password-1", "short").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, body) = c
        .change(&this_device, "new-password-1", "new-password-3")
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        c.works(&this_device).await,
        "the device that changed it stays in"
    );
    assert!(
        !c.works(&other_device).await,
        "other devices are signed out"
    );
    assert_eq!(c.emails_with_subject(CHANGED_SUBJECT).len(), 2);
    assert_eq!(
        c.login(OWNER, "new-password-3", "10.0.2.2").await.0,
        StatusCode::OK
    );

    // Guessing the current password through a session is throttled too.
    for _ in 0..4 {
        c.change(&this_device, "wrong", "new-password-4").await;
    }
    let (status, body) = c
        .change(&this_device, "new-password-3", "new-password-4")
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
}

#[tokio::test]
async fn auth_recovery_and_throttling() {
    common::with_database("nexpos_auth_it", scenario).await;
}
