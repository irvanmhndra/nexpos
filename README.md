# nexpos

Multi-tenant POS SaaS. One repo, two sides:

| Folder | What | Deploys to |
|---|---|---|
| `backend/` | **Rust API** (axum, sqlx): the API in production | `ghcr.io/irvanmhndra/nexpos-rust` → `~/nexpos` on the VPS → `https://api.nexpos.irvanmahendra.com` |
| `backend-go/` | The retired Go API (Echo v5), formerly `nexpos-api`. Kept for its migrations, which production still applies, and its integration suite, which checks the Rust API | not deployed |
| `frontend/` | React web app (Vite, TanStack Query), formerly `nexpos-web` | static `dist/` → `/var/www/nexpos-web/` on the VPS |

The Rust API replaced the Go one in December 2026; before and after, measured on production: [`backend/docs/go-vs-rust-benchmark.md`](backend/docs/go-vs-rust-benchmark.md). The Rust API must answer exactly like the Go one. The Go integration suite checks this: `just conformance <url> '<tests>'` runs it against a running server.

History of both old repos is preserved (`git log -- backend-go/…` and `git blame` work as before). The Go module path is still `github.com/irvanmhndra/nexpos-api`.

## Run locally

```bash
just dev-db     # Postgres (needs backend-go/.env, see backend-go/.env.example)
just dev-go     # Go API on :8080 (applies migrations)
just dev-api    # Rust API on :8090
just dev-web    # web on :5173
```

`just --list` shows the rest (tests, lint, migrations). See `backend-go/README.md` and `frontend/README.md` for details.

## CI/CD

- `.github/workflows/deploy.yml` runs on push to `main` and builds only the parts that changed:
  - **API** (`backend/`): fmt, clippy and tests; conformance (the Go suite against the Rust server); then image, compose, migrations and swap.
  - **Frontend:** build and deploy. It waits for the API deploy and is skipped if any API job failed.
- `.github/workflows/pr-check.yml` runs the same checks on pull requests.
- Secrets: `VPS_HOST`, `VPS_USER`, `VPS_SSH_KEY`.
