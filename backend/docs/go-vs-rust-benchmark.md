# Go → Rust: before and after

Measured on **2026-12-13** on the production VPS, just before the Go API was retired. Both backends ran side by side against **the same production database**:

| | Before | After |
|---|---|---|
| Backend | Go 1.26.10, Echo 5.4, sqlx (`ghcr.io/irvanmhndra/nexpos-go`) on `:8080` | Rust, axum 0.8, sqlx 0.8 (`ghcr.io/irvanmhndra/nexpos-rust`) on `:8090` |
| Server | Contabo VPS, 7.7 GiB RAM, Docker | same |

## Summary

| | Go | Rust |
|---|---|---|
| Same answers on production data | — | **40 of 40 endpoints byte-identical** |
| Throughput (req/s) | baseline | **1.5× to 3.1× higher** |
| p99 latency | baseline | **25% to 94% lower** |
| Failed or non-2xx requests | 0 | 0 |
| Docker image | 74.4 MB | **55.2 MB** (−26%) |
| Memory, idle after a restart | 3.0 MiB | 2.5 MiB |
| Ready after a restart | 0.80 s | 0.70 s |

## 1. Correctness first

Speed means nothing if the answers change. Three layers check that Rust answers exactly like Go:

- **On production data:** `ops/cutover-check.sh` signs in with a real account and asks both backends the same reads (lists, details of the newest orders and their receipts, settings, inventory, every report), comparing status and raw bytes. Result: **40 identical, 0 different**.
- **In CI, every push:** the Go integration suite (104 tests) runs against the Rust server with no Go to fall back on.
- **Byte for byte in CI:** `TestCompare_*` sends the same reads and refused writes to both servers and compares raw bodies.

The differences that exist on purpose are listed in `backend/README.md` (generic 500 messages, one validation message wording, 405 vs 404 on a wrong method).

## 2. Throughput and latency

`ab` (ApacheBench) on the server itself, against loopback, so nginx and TLS are left out: **20 concurrent connections, 2,000 requests per endpoint, keep-alive**, after 200 warm-up requests. One backend at a time, never both at once. Read-only endpoints, signed in as the owner. The whole set was run twice in a row.

### Second run (warm; the headline numbers)

| Endpoint | Go req/s | Rust req/s | Speed-up | p50 Go → Rust | p95 Go → Rust | p99 Go → Rust |
|---|---:|---:|---:|---:|---:|---:|
| `GET /health` | 2,633 | 8,167 | **3.1×** | 2 → 2 ms | 55 → 4 ms | 79 → 5 ms |
| `GET /api/v1/products?per_page=50` | 216 | 613 | **2.8×** | 86 → 30 ms | 142 → 55 ms | 216 → 71 ms |
| `GET /api/v1/orders?per_page=20` | 268 | 702 | **2.6×** | 70 → 24 ms | 106 → 64 ms | 173 → 83 ms |
| `GET /api/v1/inventory?per_page=50` | 259 | 542 | **2.1×** | 61 → 33 ms | 198 → 71 ms | 255 → 104 ms |
| `GET /api/v1/reports/summary` (30 days) | 664 | 989 | **1.5×** | 25 → 14 ms | 68 → 59 ms | 119 → 90 ms |

### First run (right after start)

| Endpoint | Go req/s | Rust req/s | p99 Go → Rust |
|---|---:|---:|---:|
| `GET /health` | 2,347 | 6,355 | 86 → 8 ms |
| `GET /api/v1/products?per_page=50` | 210 | 325 | 205 → 359 ms |
| `GET /api/v1/orders?per_page=20` | 214 | 518 | 241 → 134 ms |
| `GET /api/v1/inventory?per_page=50` | 196 | 536 | 323 → 102 ms |
| `GET /api/v1/reports/summary` (30 days) | 570 | 705 | 143 → 117 ms |

The one number where Rust was worse, products p99 in the first run, comes from the connection pool: it opens database connections lazily, and the first burst paid for opening them. Warm, the same endpoint was 71 ms.

### Why the gaps differ by endpoint

- **Lists (orders, products):** the Go API loaded each order's items, payments and names, and each product's variants, with queries per row. Rust loads them with one query per page. The more rows on a page, the bigger the gap.
- **`/health`:** no database work, so this is the framework's own overhead. Go's median was as fast, but its tail was long (p95 55 ms); Rust's stayed under 5 ms.
- **Reports:** the work is the SQL, which is the same in both, so the gap is the smallest.

## 3. Resources

| | Go | Rust |
|---|---|---|
| Image size | 74.4 MB | 55.2 MB |
| Memory, idle, just after the load test | 9.4 MiB | 18.4 MiB |
| Memory, idle, just after a restart | 3.0 MiB | 2.5 MiB |
| Ready after `docker restart` (includes stopping) | 795 ms | 698 ms |

Rust held more memory after the load test: its runtime keeps a worker thread per CPU core and the pool keeps its connections open. Both are far below what the server has. Memory **during** load wasn't recorded.

## 4. Other improvements that came with the rewrite

Not speed, but found or fixed while pinning Go's behaviour down for the port:

- **Tenant checks:** a customer of another company was accepted on order create and update, and another company's branch on shift open; both now return 404/403 instead of reaching the database. The inventory list could show another company's branch name.
- **Postgres 18:** a delete blocked by a RESTRICT foreign key returns `23001`, not `23503`; Go answered 500 instead of the intended message.
- **Errors:** internal errors no longer send their cause to the client.
- **Transactions:** stock opname creation, settlement creation and purchase order creation now commit or fail as a whole; Go could leave half-written rows.
- **Deploy:** one compose file for the whole stack; migrations run with the standard `migrate/migrate` image; the API and Postgres listen on localhost only.

## 5. Limits of these numbers

- **Little data.** There are no customers yet, so most of a request's time is per-request overhead rather than database work. Gaps on the list endpoints should grow with more rows per page.
- **Loopback.** nginx, TLS and the network are left out; real users see those costs on top, equally for both.
- **One client process.** `ab` is single-threaded; at 8,000 req/s on `/health` the client may be the limit, so Rust's real ceiling there may be higher.
- **Two runs.** Enough to see the direction and size of the gaps, not a statistical study.

## 6. How to measure again

The Go API isn't deployed any more, but its last image is still in GHCR. On the server, run it next to the Rust API for a while (it reads the same `.env`; recent migrations may stop it from working at some point):

```bash
docker run -d --rm --name nexpos_go_bench --network nexpos_default --env-file ~/nexpos/.env \
  -e SERVER_PORT=8081 -p 127.0.0.1:8081:8081 ghcr.io/irvanmhndra/nexpos-go:latest
```

Same answers (`ops/cutover-check.sh`, here Go on 8081 and Rust on 8080):

```bash
GO_URL=http://127.0.0.1:8081 RUST_URL=http://127.0.0.1:8080 bash cutover-check.sh
```

Speed (`apt-get install -y apache2-utils` for `ab`; `TOKEN` is an access token from `POST /api/v1/auth/login`):

```bash
FROM=$(date -d '30 days ago' +%F); TO=$(date +%F)
for path in /health "/api/v1/products?per_page=50" "/api/v1/orders?per_page=20" "/api/v1/inventory?per_page=50" "/api/v1/reports/summary?date_from=$FROM&date_to=$TO"; do
  for port in 8081 8080; do
    ab -q -k -c 20 -n 200 -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$port$path" > /dev/null
    echo "== :$port $path"
    ab -q -k -c 20 -n 2000 -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$port$path" | grep -E "Requests per second|Failed requests|Non-2xx|  50%|  95%|  99%"
  done
done
```

Resources:

```bash
docker image ls --format '{{.Repository}}:{{.Tag}}  {{.Size}}' | grep nexpos
docker stats --no-stream --format 'table {{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}' nexpos_api nexpos_go_bench
```

Then `docker stop nexpos_go_bench`.
