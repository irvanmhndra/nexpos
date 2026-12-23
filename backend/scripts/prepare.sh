#!/usr/bin/env bash
# Checks every `query!` against the migrations, in a throwaway database, and saves
# what the build needs to know in backend/.sqlx. Run it after changing SQL or a
# migration, and commit the result. Needs `cargo install sqlx-cli` and a local
# Postgres (override with PGHOST, PGPORT, PGUSER, PGPASSWORD).
set -euo pipefail

cd "$(dirname "$0")/.."
export PGHOST="${PGHOST:-127.0.0.1}" PGPORT="${PGPORT:-5432}" PGUSER="${PGUSER:-$(whoami)}" PGPASSWORD="${PGPASSWORD:-}"
db="nexpos_prepare_$$"

psql -q -d postgres -c "CREATE DATABASE $db"
trap 'psql -q -d postgres -c "DROP DATABASE IF EXISTS $db WITH (FORCE)"' EXIT
for file in ../backend-go/migrations/*.up.sql; do
  psql -q -d "$db" -v ON_ERROR_STOP=1 -f "$file" >/dev/null
done
DATABASE_URL="postgres://$PGUSER${PGPASSWORD:+:$PGPASSWORD}@$PGHOST:$PGPORT/$db" \
  cargo sqlx prepare --workspace -- --all-targets
