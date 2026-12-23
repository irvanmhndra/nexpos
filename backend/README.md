# nexpos Rust API

The rewrite of `../backend-go`, and the API in production since the Go API was retired (see Production below). Plan: `../backend-go/docs/rust-rewrite-plan.md`.

## Rules

- **Wire-compatible.** Same routes, the same JSON envelope (`crates/http/src/envelope.rs`), the same error codes (`crates/http/src/error.rs`), and the same status codes. The web app must not notice which backend answered.
- **Migrations are plain SQL in `../backend-go/migrations`.** Production applies them with `migrate/migrate` before each deploy (see Production). Add new ones there, numbered after the last, with an up and a down file, until they move into this folder.
- **Done means conformant.** The whole Go integration suite passes against this server alone:

  ```bash
  just conformance-local  # throwaway DB, Go + Rust servers, the whole suite, cleanup
  ```

  Rust runs with no Go upstream, so a route it doesn't serve fails its test. Go only answers the tests that compare the two byte for byte.

## Layout

| Crate | What |
|---|---|
| `crates/domain` | pure rules: session tokens, bcrypt (Go's `$2a$` format), company codes |
| `crates/db` | sqlx queries on the Go schema. Fixed SQL is `query!`, checked at compile time from `.sqlx/`; run `just prepare` after changing it or a migration. SQL built from a column list is checked by the tests only |
| `crates/app` | use cases: flows with several steps (orders, purchase orders, stock counts), each owning its transaction; no axum, so they run without a web request |
| `crates/http` | routers, envelope, `AppError`, extractors (`JsonBody`, `Validator`, `AuthUser`, `ClientInfo`, `QueryParams`, `RawId`) that fail exactly like Echo + go-playground + strconv, Go-style timestamps, middleware |
| `crates/server` | binary: env config (same `POSTGRES_*` and `JWT_*_EXPIRES_*` as Go, `SERVER_PORT` default 8090, `DB_TIMEZONE`), pool, tracing, graceful shutdown |

## Ported

| Group | Routes | Conformance |
|---|---|---|
| health | `/health`, `/health/live`, `/health/ready` | `TestHealth_*` |
| auth | `POST /api/v1/auth/{login,register,refresh,logout}` + the `AuthUser` extractor | `TestAuth*`, `TestMigration036_*` |
| branches | `/api/v1/branches`, `/api/v1/branches/{id}` (list, create, get, update, delete) | `TestBranch*` |
| customers | `/api/v1/customers`, `/api/v1/customers/{id}` | `TestCustomer*` |
| product categories | `/api/v1/product-categories`, `/all`, `/{id}` | `TestCategory*` |
| company settings | `GET`/`PUT /api/v1/company-settings` | `TestCompanySettings*` |
| reports | `/api/v1/reports/{summary,sales-trend,top-products,category-revenue,payment-methods,hourly-sales}` | `TestReport*` |
| products | `/api/v1/products`, `/lookup`, `/{id}` (writes run in one transaction) | `TestProductRead*`, `TestProductWrite*`, `TestProduct_*` |
| suppliers | `/api/v1/suppliers`, `/{id}` | `TestSupplier*` |
| users | `/api/v1/users`, `/{id}`, `/{id}/status` | `TestUser_*` |
| expenses | `/api/v1/expense-categories`, `/api/v1/expenses`, `/summary` | `TestExpense*` |
| promotions | `/api/v1/promotions`, `/{id}` | `TestPromotion*` |
| uploads | `POST /api/v1/uploads` (R2, signed with SigV4 in `storage.rs`) | `TestUpload*`; the real R2 path is unverified |
| orders, receipts | `/api/v1/orders`, `/preview`, `/{id}`, `/{id}/{confirm,payments,complete,cancel,void,refund,receipt}` | `TestOrder*`, `TestReceipt*`, `TestConcurrency_*` |
| inventory | `/api/v1/inventory`, `/stats`, `/adjust`, `/{variantId}/min-stock`, `/movements`, `/movements/stats` | `TestInventory*` |
| purchase orders | `/api/v1/purchase-orders`, `/{id}`, `/{id}/receive` | `TestPurchaseOrder*` |
| shifts | `/api/v1/shifts`, `/current`, `/{id}`, `/{id}/close` | `TestShift*` |
| stock opnames | `/api/v1/stock-opnames`, `/{id}`, `/{id}/items`, `/{id}/items/{itemId}`, `/{id}/{complete,cancel}` | `TestStockOpname*` |
| daily settlements | `/api/v1/daily-settlements`, `/report`, `/{id}`, `/{id}/items`, `/{id}/items/{itemId}`, `/{id}/finalize` | `TestDailySettlement*` |

`TestCompare_ReadsAreByteIdentical` and `TestCompare_MoneyCoreIsByteIdentical` also send the same reads and refused writes to both servers on the same data and compare status and raw bytes. Differences on purpose: internal errors say only "internal server error" here, a list sent as a non-list says "must be a sequence" where Go names its own type, and a wrong method is 405 where Echo 5.4 says 404. A successful write's response can also differ from Go's in `ordered_at`, `opened_at`, and `counted_at`: same instant, but Go prints its process clock with nanoseconds where this prints the database zone with microseconds.

Sessions and passwords are interchangeable with Go: a token or account made by one backend works on the other.

Timestamps are rendered like Go's `time.Time` in the database's TimeZone. sqlx starts sessions in UTC, so set `DB_TIMEZONE` (IANA name, default `UTC`, which is what production uses) to the database's zone; locally that is usually `Asia/Jakarta`. It sets each session's time zone, which reports depend on, and the zone timestamps are shown in.

Go quirks kept on purpose, because the web app sees them: `"<X> not found not found"` messages, pagination `count` always 0, an empty-string optional email failing validation, a refund leaving the order's `payment_status` as it was, a purchase order going to the session's branch rather than `branch_id` in the body, and only the complete endpoint saving a receipt (auto-completing doesn't).

## Platform panel

`/api/platform/v1` (`crates/http/src/platform.rs`) is for the internal team, so support work goes through the application instead of the database. It is part of the API in production; the retired Go API never had it.

| Route | What | Who |
|---|---|---|
| `POST /auth/login`, `/auth/logout`, `GET /auth/me` | staff accounts and tokens of their own (8 hours, no refresh; 5 wrong passwords lock for 15 minutes) | anyone |
| `GET /companies`, `/companies/{id}` | every company with users, branches, 30-day orders and revenue, last order | all roles |
| `POST /companies/{id}/suspend`, `/activate` | sets `companies.is_active`; a suspended company can't sign in and its sessions stop | admin, ops |
| `POST /companies/{id}/support-session` | a 30-minute tenant token as the company's owner, read-only, for the ordinary web app | all roles |
| `GET /audit-logs` | who did what, to which company, why, and what changed | all roles |
| `GET`/`POST /staff`, `PUT /staff/{id}` | staff accounts, roles, and which companies each may see | admin |

Rules: every read is limited to the companies a staff member may see (others answer 404); every write needs a `reason` and writes its audit line in the same transaction; staff and tenant tokens live in different tables and are not accepted by each other's routes.

The web UI is at `/platform` in the frontend (`frontend/src/platform/`): its own sign-in, the company list and detail, suspend and reactivate, support sessions (the ordinary app in a new tab, with a read-only banner), the audit log, and staff accounts for admins.

The first admin comes from `PLATFORM_ADMIN_EMAIL` and `PLATFORM_ADMIN_PASSWORD` in the environment, created at startup if no account has that email. Remove the password from the environment afterwards. Not built yet: 2FA, and write actions on tenant data (corrections go through tenant accounts for now).

Tests: `crates/http/tests/platform.rs`, which needs `DATABASE_URL` and runs in a throwaway database.

## Sign-in, passwords, and email

Sessions are opaque random tokens; only their SHA-256 is stored (`user_sessions`), so a session can be revoked at once. There is no JWT: `JWT_ACCESS_EXPIRES_HOURS` and `JWT_REFRESH_EXPIRES_DAYS` only set the lifetimes, and `JWT_SECRET` is unused.

| Route | What |
|---|---|
| `POST /api/v1/auth/login` | throttled: 5 failures for one email from one address, or 30 from one address over all emails, in 15 minutes answer `429 TOO_MANY_ATTEMPTS`. A good sign-in clears that address's failures. |
| `POST /api/v1/auth/forgot-password` | `{email}`; always the same `200`. Active users of active companies get a link (`APP_URL/reset-password?token=…`, 1 hour, single use, at most 3 an hour). |
| `POST /api/v1/auth/reset-password` | `{token, password}`; sets the password, voids the user's other links, signs them out everywhere. A bad link is `400 INVALID_RESET_TOKEN`. |
| `POST /api/v1/auth/change-password` | signed in, `{current_password, new_password}`; signs out every other session. A wrong current password is `400 INVALID_CURRENT_PASSWORD` and counts as a failed sign-in. |

Failed attempts live in `login_attempts` and reset tokens (hashed) in `password_reset_tokens` (migration 000039). The client address is the peer, or `X-Real-IP` when `TRUST_PROXY=true` (set in the production compose file, since nginx sets the header).

Email (`crates/http/src/mail.rs`) goes over plain SMTP, so any provider works: `SMTP_HOST`, `SMTP_PORT` (465 TLS, 587 STARTTLS, anything else plain), `SMTP_USERNAME`, `SMTP_PASSWORD`, `MAIL_FROM` (`NexPOS <noreply@your-domain>`). Without `SMTP_HOST` emails are written to the log instead, reset links included. Sending happens in the background; failures are logged. Emails sent: welcome on registration, the reset link, and "your password was changed".

Tests: `crates/http/tests/auth.rs` (emails caught in memory).

## Production

How it compares with the Go API it replaced, measured on production: [`docs/go-vs-rust-benchmark.md`](docs/go-vs-rust-benchmark.md) (same answers on 40 of 40 endpoints, 1.5× to 3.1× the throughput).


`docker-compose.prod.yml` is the whole production stack (project `nexpos` in `~/nexpos` on the VPS): Postgres, this API, and a one-shot `migrate` service (`migrate/migrate`, applying `backend-go/migrations`). The API took over the Go API's service name, container (`nexpos_api`) and port (`127.0.0.1:8080`), so nginx didn't change. The deploy job copies the compose file and the migrations, runs `docker compose run --rm migrate`, then `up -d`, and fails unless `/health/ready` answers.

Which backend answers: `curl -s -o /dev/null -w '%{http_code}\n' -X PATCH https://api.nexpos.irvanmahendra.com/api/v1/branches` is `405` from Rust (`401` from Go).

To go back to Go in an emergency, on the server: set the `nexpos-api` image in `~/nexpos/docker-compose.yml` to `ghcr.io/irvanmhndra/nexpos-go:latest` and `docker compose up -d nexpos-api`. Both read the same schema. The next deploy puts Rust back.

`backend-go/` stays for now for its migrations and for the integration suite, which the conformance job runs against this server; it is not built or deployed. Moving the migrations here and deleting it is the last step.

## Commands

```bash
just dev-api     # run on :8090
just test-api    # fmt --check, clippy -D warnings, tests (set DATABASE_URL to also test a live DB)
```
