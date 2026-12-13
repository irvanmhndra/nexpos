#!/usr/bin/env bash
# Run ON THE VPS before pointing nginx at the Rust API. Signs in with a real
# account and asks Go (:8080) and Rust (:8090) the same reads on production
# data, then reports any endpoint where the status or body differ. Read-only:
# the only write is the sign-in session it creates.
#
#   bash cutover-check.sh            # prompts for the email and password
#
# A difference is saved under ./cutover-diff/ for a look with `diff`.
set -uo pipefail

go=${GO_URL:-http://127.0.0.1:8080}
rust=${RUST_URL:-http://127.0.0.1:8090}
out=./cutover-diff
mkdir -p "$out"

for url in "$go" "$rust"; do
  if ! curl -sf "$url/health/ready" >/dev/null; then
    echo "not ready: $url — is the container running? (docker ps)" >&2
    exit 1
  fi
done

read -r -p "Email: " email
read -r -s -p "Password: " password
echo
# Escape for JSON: backslashes first, then quotes.
json() { local v=${1//\\/\\\\}; printf '%s' "${v//\"/\\\"}"; }
body=$(printf '{"email":"%s","password":"%s"}' "$(json "$email")" "$(json "$password")")
token=$(curl -s -X POST "$go/api/v1/auth/login" -H 'Content-Type: application/json' -d "$body" |
  sed -n 's/.*"access_token":"\([^"]*\)".*/\1/p')
unset password body
if [ -z "$token" ]; then
  echo "sign-in failed" >&2
  exit 1
fi

today=$(date +%F)
month_ago=$(date -d '30 days ago' +%F 2>/dev/null || date -v-30d +%F)
range="date_from=$month_ago&date_to=$today"
paths=(
  /health
  /api/v1/branches /api/v1/customers /api/v1/users
  /api/v1/product-categories /api/v1/product-categories/all
  /api/v1/products "/api/v1/products?per_page=100"
  /api/v1/company-settings
  /api/v1/suppliers /api/v1/promotions /api/v1/expense-categories /api/v1/expenses
  "/api/v1/expenses/summary?$range"
  "/api/v1/orders?per_page=50" "/api/v1/orders?status=completed&per_page=50"
  /api/v1/inventory /api/v1/inventory/stats /api/v1/inventory/movements /api/v1/inventory/movements/stats
  /api/v1/purchase-orders /api/v1/shifts /api/v1/stock-opnames /api/v1/daily-settlements
  "/api/v1/reports/summary?$range" "/api/v1/reports/sales-trend?$range"
  "/api/v1/reports/top-products?$range" "/api/v1/reports/category-revenue?$range"
  "/api/v1/reports/payment-methods?$range" "/api/v1/reports/hourly-sales?$range"
)

# Details of the newest orders too, with their receipts.
ids=$(curl -s "$go/api/v1/orders?per_page=5" -H "Authorization: Bearer $token" |
  grep -oE '\{"id":[0-9]+,"order_no"' | grep -oE '[0-9]+')
for id in $ids; do paths+=("/api/v1/orders/$id" "/api/v1/orders/$id/receipt"); done

fetch() { curl -s -o "$2" -w '%{http_code}' "$1" -H "Authorization: Bearer $token"; }

same=0; differ=0
for p in "${paths[@]}"; do
  name=$(echo "$p" | tr '/?&=' '____')
  gs=$(fetch "$go$p" "$out/$name.go")
  rs=$(fetch "$rust$p" "$out/$name.rust")
  if [ "$gs" = "$rs" ] && cmp -s "$out/$name.go" "$out/$name.rust"; then
    same=$((same + 1)); rm -f "$out/$name.go" "$out/$name.rust"
  else
    differ=$((differ + 1)); echo "DIFF $p  (go $gs, rust $rs)  → $out/$name.{go,rust}"
  fi
done

curl -s -X POST "$go/api/v1/auth/logout" -H "Authorization: Bearer $token" >/dev/null
echo "$same identical, $differ different"
[ "$differ" -eq 0 ]
