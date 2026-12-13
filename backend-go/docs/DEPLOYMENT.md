# Nexpos Deployment Guide

## Subdomains
- **nexpos.irvanmahendra.com** → nexpos-web (React static files)
- **api.nexpos.irvanmahendra.com** → nexpos-api (Go API via Docker, port 8080)

---

## 1. VPS Initial Setup

### As root
```bash
mkdir -p /var/www/nexpos-web
chown -R deploy:deploy /var/www/nexpos-web
```

### As deploy user
```bash
mkdir -p ~/nexpos
```

Create `~/nexpos/.env`:
```bash
tee ~/nexpos/.env > /dev/null <<'EOF'
# Server
SERVER_PORT=8080
SERVER_ENV=production

# PostgreSQL
POSTGRES_HOST=nexpos_db
POSTGRES_PORT=5432
POSTGRES_USER=nexpos_user
POSTGRES_PASSWORD=your_postgres_password
POSTGRES_DB=nexpos_db
POSTGRES_SSLMODE=disable

# JWT
JWT_SECRET=your_jwt_secret_here
JWT_ACCESS_EXPIRES_HOURS=2
JWT_REFRESH_EXPIRES_DAYS=7
EOF
chmod 600 ~/nexpos/.env
```

Copy `docker-compose.yml` to VPS:
```bash
scp docker-compose.yml deploy@<VPS_IP>:~/nexpos/
```

Login to GHCR on VPS (one-time):
```bash
echo <GHCR_TOKEN> | docker login ghcr.io -u irvanmhndra --password-stdin
```

Start services:
```bash
cd ~/nexpos
docker compose up -d
```

---

## 2. Nginx and HTTPS

The nginx site lives in the repo as `ops/nginx.conf`; never edit it on the server. The `nginx` workflow installs it whenever it changes on `main` (or on demand: Actions → nginx → Run workflow), through `install-nginx-site`, which runs `nginx -t` and keeps the previous version if the check fails. The shared pieces (security headers, gzip, the sign-in rate limit, HTTP→HTTPS) come from the `vps` repo.

On a fresh server, get the certificate first, since the config names it (as root):

```bash
certbot certonly --nginx -d nexpos.irvanmahendra.com -d api.nexpos.irvanmahendra.com
```

Then run the `nginx` workflow. certbot only renews from then on.

---

## 3. GitHub Actions Secrets

Add to **both** repos (Settings → Secrets → Actions):

| Secret | Value |
|--------|-------|
| `VPS_HOST` | your VPS IP |
| `VPS_USER` | `deploy` |
| `VPS_SSH_KEY` | private SSH key for deploy user |
| `GHCR_TOKEN` | GitHub personal access token (with `write:packages`) |

---

## 4. DNS Records

```
nexpos.irvanmahendra.com     A   <VPS_IP>
api.nexpos.irvanmahendra.com A   <VPS_IP>
```

---

## Useful Commands

```bash
# API logs
docker logs nexpos_api -f

# PostgreSQL logs
docker logs nexpos_db -f


# Restart API
docker compose -f ~/nexpos/docker-compose.yml restart nexpos-api

# Manual PostgreSQL migration
docker exec nexpos_api sh -c '/app/migrate -path /app/migrations -database "postgres://$POSTGRES_USER:$POSTGRES_PASSWORD@$POSTGRES_HOST:$POSTGRES_PORT/$POSTGRES_DB?sslmode=$POSTGRES_SSLMODE" up'

```
