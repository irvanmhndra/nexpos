# nexpos

Multi-tenant POS, live at nexpos.irvanmahendra.com. Rust API (`backend/`), React web app (`frontend/`). Pushing `main` deploys.

## Run

```sh
createdb nexpos_dev
migrate -path backend-go/migrations -database "postgres://$USER@127.0.0.1:5432/nexpos_dev?sslmode=disable" up
cd backend && POSTGRES_USER=$USER POSTGRES_DB=nexpos_dev cargo run --bin nexpos-server   # :8090
VITE_ENABLE_MSW=false VITE_API_BASE_URL=http://localhost:8090/api/v1 just dev-web        # :5173
```

There is no seed command: register a company in the app.

## Test

- `cd backend && DATABASE_URL=postgres://$USER@127.0.0.1:5432/postgres cargo test`
- `just conformance-local [regex]`: the Go suite against this API on a throwaway database. Run it before handing over an API change.
- `npm run lint --prefix frontend && npm run build --prefix frontend`

## Traps

- **Migrations live in `backend-go/migrations`**, also new ones. The rest of `backend-go/` is retired: it is a test suite, not a place for features.
- Answers must stay as Go gave them: `crates/http/src/{envelope,error,money,time}.rs`. Don't tidy a format or message that looks odd.
- Every route names the permission it takes (`Can<P>` in `crates/http/src/access.rs`). A new permission needs a migration that grants it to the existing roles, the same rows in `backend-go/tests/testutil/db.go`, and an entry in `frontend/src/utils/permissions.ts`.
- A user may be limited to some branches (`users.all_branches`, `user_branches`); whoever has `branches.manage` never is. A route staff can reach that takes or returns a branch checks `AuthUser::works_in` / `branch_filter`, and an order at another branch is a 404.
- Costs (`standard_cost`, `unit_cost`, `cogs_amount`, stock value) are left out of the answer unless `access::sees_costs`. A new field that tells a cost goes through it too.
- Cash belongs to the shift in `payments.shift_id` / `refund_shift_id`, chosen in `nexpos_app::shifts::drawer`; never add up a branch's cash by time.
- Sessions run in `DB_TIMEZONE`, because the SQL depends on it. sqlx alone would use UTC.
- The mock API (msw) can be on in development. Turn it off to see the real one.
- UI copy is Indonesian.
- `frontend/src/platform/` is the internal panel, with its own sign-in.
