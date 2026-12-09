# Deployment guide — Pinpoint

**Current release:** 4.0.0 · **Stack:** one Rust crate (`pinpoint-desktop`) with an Axum server, a desktop client, an Android app and a web client served by the same server.

Release assets: the signed universal Android APK, `pinpoint-desktop-linux-x64-4.0.0.zip`, `pinpoint-desktop-macos-4.0.0.zip`, `pinpoint-desktop-windows-x64-4.0.0.zip`, `pinpoint-server-linux-x64-4.0.0.zip`, `pinpoint-server-macos-4.0.0.zip`, and `pinpoint-server-windows-x64-4.0.0.zip`. The macOS desktop ZIP contains an unsigned `Pinpoint.app` bundle with Info.plist/icns; the Linux desktop ZIP contains the binary, `pinpoint.desktop` and icon. All server zips include the web client; run one and open `http://127.0.0.1:8080/`. The tag workflow builds the Windows ZIPs on `windows-latest`, Linux on `ubuntu-latest` and macOS on `macos-latest`; each job runs the built server and checks `/health`, `/` and `/privacy`, Linux launches the desktop under Xvfb, and macOS opens the app bundle before packaging.

This page covers the supported paths: local in-memory, local PostgreSQL, the Docker Compose stack, a production checklist, the desktop/Android builds and the verification gate. The archived Go/Python/Kotlin prototypes are not buildable from this tree; see ADR-0007.

---

## 1. Local (single binary, in-memory)

```bash
cargo run --bin pinpoint-server
# http://127.0.0.1:8000/
```

- `BIND_ADDR` defaults to `127.0.0.1:8000`.
- Without `DATABASE_URL` the store is in-memory: data is lost on restart. Fine for a demo, not for friends.
- The web client is embedded in the binary; there is no separate frontend build.
- No demo accounts are seeded. Register on the login screen.
- `GET /health` answers with a small JSON status.

## 2. Local with PostgreSQL

```bash
export DATABASE_URL=postgresql://pinpoint:$POSTGRES_PASSWORD@localhost:5432/pinpoint
cargo run --bin pinpoint-server
```

- With Compose, Postgres has no host port by default. To run the server natively against the Compose database, start it with `docker compose -f docker-compose.yml -f docker-compose.dev-db.yml up -d db`, which publishes it on `127.0.0.1:5432` only.
- Migrations v1-25 are applied at startup, by each service as its own role. A role that does not own a table skips the statements whose index or column already exists and leaves the rest to the table's owner; a migration stays unrecorded, with a log line, until that owner's service has finished it.
- Sessions become PostgreSQL-authoritative: every authenticated `/api/` request reads the session row, so a revocation on another replica takes effect on the next request.
- Session lifetime: `PINPOINT_SESSION_IDLE_MINUTES` and `PINPOINT_SESSION_MAX_DAYS` (default 30). The compose stack sets the idle limit to 30 minutes unless `.env` says otherwise; the server on its own defaults to 120 minutes. A malformed value, such as `soon`, `0` or a limit past one year (idle) or ten years (absolute), stops the server at startup and names the variable. It never falls back to the default. The same holds for `TRUST_PROXY` (accepts `1`, `true`, `yes`, `0`, `false`, `no`, or unset) and `DATA_ENCRYPTION_KEY`.
- Database pool, per service: `PINPOINT_DB_MAX_CONNECTIONS` (default 10, from 1 to 200), `PINPOINT_DB_ACQUIRE_TIMEOUT_SECS` (default 5, from 1 to 300) and `PINPOINT_DB_STATEMENT_TIMEOUT_MS` (default 0, no limit; up to one hour). Each new connection applies the statement limit, so a runaway query ends with an error. The migrate and admin tools keep their own small pools.
- The private trail is pruned hourly after 7 days.

## 3. Full stack with Docker Compose

```bash
docker compose up --build -d
docker compose ps
curl -fsS http://127.0.0.1:8000/health
# then open http://127.0.0.1:8000/ in a browser: the web app
```

- `gateway` (nginx) is the only client entrypoint. It publishes only on loopback: `127.0.0.1:8000` HTTP and `127.0.0.1:8443` HTTPS. For a public host, start the `caddy` profile (`docker compose --profile public up -d`) with `PINPOINT_DOMAIN` set to your hostname; Caddy obtains the certificate and is the only container on ports 80 and 443. It routes `/api/v1/auth`, `/api/v1/users`, `/api/v1/locations`, `/api/v1/messages`, `/map` and `/` (the web app, below) to healthy replicas; any other `/api/` path answers 404 at the gateway.
- Services: `auth` (:8001), `users` (:8002), `locations` (:8003), `map` (:8004), `messages` (:8007, via the gateway), `diag` (:8005), `admin` (:8006), `web` (:8008), `db` (Postgres 16) and `db-backup`.
- `web` is the browser app. The web client is embedded in `pinpoint-server`, so `web` runs that binary for its static files only: it gets no `DATABASE_URL`, no keys and no secrets, and holds nothing. The gateway sends it every path that is not an API or map route (`/`, `/app.js`, `/vendor/...`, `/sw.js`, `/privacy`), for `GET` and `HEAD` only. The app calls the real services through the same gateway origin, so the session cookie and CSRF token work. After `docker compose up --build -d`, `http://127.0.0.1:8000/` opens the app; before this service existed it showed a JSON banner. The `client` profile is still only the native desktop GUI.
- Hosted servers use HTTPS: start the `public` profile with `PINPOINT_DOMAIN` set. The session cookie is `Secure` for every host except `localhost`, `127.0.0.1` and `::1`, so a browser that reaches a hosted name over plain HTTP does not keep the session.
- Each app service runs two replicas by default; the gateway retries another healthy replica.
- Only `gateway` (loopback) and, with the `public` profile, `caddy` publish a port. `diag` and `admin` are reached through the gateway at `/api/v1/diagnostics/` and `/api/v1/admin/`, and `db` has no host port unless `docker-compose.dev-db.yml` is added.
- The gateway answers `/api/v1/admin/` only from the host and the Docker network (`allow`/`deny` in `docker/nginx-gateway.conf`). To administer from elsewhere, use an SSH tunnel to the host.
- First boot: the `migrate` service applies the schema as the `pinpoint_migrator` role and exits (it needs `MIGRATOR_DB_PWD` in `.env`). The services start only after it finishes, and they refuse to start on an old schema. The migrator owns every table, so the services can read and write data but cannot change the schema. Then apply the least-privilege grants and the cross-domain foreign keys as the superuser:

```bash
docker exec -i pinpoint-db psql -U pinpoint -d pinpoint < db/02-grants.sql
docker exec -i pinpoint-db psql -U pinpoint -d pinpoint < db/init/03-fks.sql
```

- An existing database made before the migrator role: create the role with the `MIGRATOR_DB_PWD` password, then run `db/migrate-to-migrator.sql` once as the superuser. It moves ownership of the schema to the migrator and is safe to run twice.

- Optional demo clients (real headless clients, not server-side seeds):

```bash
docker compose --profile demo up -d alice bob
```

- `db-backup` runs `pg_dump` every five minutes, encrypts each dump (AES-256-CBC, PBKDF2) to `/backups/*.dump.enc`, and keeps the last 24. It needs `PINPOINT_BACKUP_PASSPHRASE` in `.env`. Postgres is a single primary; streaming replication/Patroni is a production step beyond this file.
- For a self-signed TLS dev gateway: `./docker/gen-certs.sh && docker compose -f docker-compose.yml -f docker-compose.https.yml up -d`.
- The internal gateway name is allowed plaintext only through `PINPOINT_ALLOW_PLAINTEXT_HOSTS=gateway`; every other host requires HTTPS.

### Encrypted backups and restore

Dumps made before encryption was added are plaintext `.sql` files in the `db-backup` volume. They are not rotated automatically. Copy the newest one off-host if you still need it, then delete the `.sql` files. For an off-host copy use the wrapper:

```powershell
$env:PINPOINT_BACKUP_PASSPHRASE = "a long passphrase kept outside the repository"
powershell -ExecutionPolicy Bypass -File scripts/backup-db.ps1 -OutDir <backup-dir>
```

It streams `pg_dump --format=custom` from the db container, encrypts with AES-256-CBC + PBKDF2 (200,000 iterations) through openssl, decrypts the result and compares SHA-256 hashes, and only then deletes the plaintext temporary file. Without `PINPOINT_BACKUP_PASSPHRASE` it refuses to run; it never writes an unencrypted backup. `-SelfTest` checks the crypto path without Docker.

Restore into the running stack:

```powershell
$env:PINPOINT_BACKUP_PASSPHRASE = "the same passphrase"
powershell -ExecutionPolicy Bypass -File scripts/restore-db.ps1 `
  -File <backup-dir>\pinpoint-20260101T120000.dump.enc -ConfirmRestore
```

The restore script checks the `PGDMP` archive header and runs `pg_restore --clean --if-exists --no-owner`, which **replaces the current objects**. Stop the application services first, rehearse on a disposable database, and keep the passphrase stored separately from the backups. The restore script also accepts a `.dump.enc` file copied out of the `db-backup` volume.

## 4. Production checklist

The hardening checklist in [`docs/SECURITY.md`](SECURITY.md) is the one list of what must be true before a public deployment. The steps below are the operator's part of it.

- Use the `public` profile above (Caddy terminates TLS and the gateway trusts only its forwarding headers) and enable HSTS at the proxy. HTTPS sessions use `__Host-pinpoint_session` with `Secure`, `HttpOnly`, `SameSite=Lax`, `Path=/` and no `Domain`.
- Set `DATABASE_URL` to a managed Postgres instance; enable backups and monitoring. The server applies migrations.
- Keep `PINPOINT_SESSION_IDLE_MINUTES=30` for a public host. The compose services already default to it; check `.env` does not raise it. Keep `PINPOINT_SESSION_MAX_DAYS=30`.
- Set `PINPOINT_TILE_URL` to a self-hosted ODbL tile source. Never use `tile.openstreetmap.org`; the bundled fallback is demo-only.
- Promote the first administrator deliberately; no demo accounts are seeded:

```sql
update pinpoint_users set role = 'administrator' where email = '<real email>';
```

- Keep `PINPOINT_SEARCH_AUTOCOMPLETE` off unless a self-hosted Nominatim autocomplete endpoint is configured.
- Rate limits: the per-client auth buckets (login 30/5 min, register 10/h, anonymous/recovery and OAuth 20/10 min, diagnostics 10/h, user lookup 60/min) are counted in Postgres, so every replica shares one allowance. The HMAC key is derived from `DATA_ENCRYPTION_KEY`, so all replicas need the same value; without a database each process keeps its own counter. Authenticated writes 120/min/account, tiles 1200/min, search/reverse 60/min, route 120/min stay per process.
- Run `cargo audit` in CI and review the accepted advisories in `audit.toml`.
- Put a WAF/CDN in front, enable log rotation, and run a pen-test before sharing with real users.

## 5. Desktop build

```bash
cargo build --release --locked
```

The Windows binary is `target\release\pinpoint-desktop.exe`. Run it with:

```bash
pinpoint-desktop.exe --backend https://pinpoint.example
```

- Plain HTTP is accepted only for loopback (`localhost`, `127.0.0.1`, `::1`, Android emulator `10.0.2.2`). Any other host must be HTTPS (ADR-0006).
- `--screenshot <path>` captures a headless smoke screenshot after 120 frames.
- The CI Windows artifact is `pinpoint-desktop-windows.zip` containing `pinpoint-desktop.exe`.
- A packaged build that uses the desktop web assets resolves `web/` next to the executable, from the current directory, or through `PINPOINT_WEB_ROOT`.

## 6. Android

```powershell
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
$env:ANDROID_NDK_HOME = "$env:ANDROID_HOME\ndk\27.2.12479018"
$env:JAVA_HOME = "C:\Program Files\Eclipse Adoptium\jdk-21.0.13+9"
cd android
.\gradlew.bat assembleDebug -Pabi=arm64-v8a
adb install -r -d -t app\build\outputs\apk\debug\app-debug.apk
adb shell am start -n com.pinpoint.desktop/.PinpointActivity
```

- The emulator reaches the host at `http://10.0.2.2:8080`; run `BIND_ADDR=0.0.0.0:8080 cargo run --bin pinpoint-server`.
- The APK is assembled by Gradle, not by cargo-apk's generated APK (ADR-0017). Java is only used for platform APIs with no Rust binding.
- The debug manifest sets `allowBackup=0` and `usesCleartextTraffic=0`; release signing needs the keystore secrets.
- Pushing a `vX.Y.Z` tag that matches `Cargo.toml` builds one signed universal APK (`arm64-v8a` + `armeabi-v7a`), verifies the certificate and creates a draft GitHub release.
- Before the draft, the workflow runs `scripts/check-release.ps1 -Apk` so a versionName/versionCode/ABI mismatch fails the release job.
- The release job writes `SHA256SUMS.txt` with the SHA-256 of every asset, checks it with `sha256sum -c` and attaches it to the draft. A manual run keeps it as the `release-checksums` artifact. To check a download, run `sha256sum -c SHA256SUMS.txt` in the folder that holds the files.
- The release job checks out the tag, re-runs the same APK check on the downloaded artifact and uses `RELEASE_NOTES.md` as the draft body. It also extracts both Windows ZIPs and checks their exe names and README version, and re-verifies the APK signature with `apksigner` (a tag release rejects the throwaway build key).
- Separate verification jobs run every downloaded package: `windows-latest` runs `pinpoint-desktop.exe --help` and the server (`/health`, `/privacy`, `/`); `ubuntu-latest` runs the downloaded Linux binary under Xvfb and requires a screenshot; `macos-latest` checks the app's `Info.plist` version and opens the downloaded `Pinpoint.app`, requiring the process to stay alive. All must pass before the draft is created.
- A manual `Release` run performs the same checkout/aapt/downloaded-APK check and skips only the draft creation, so the gate can be exercised without a tag.
- The published demo release uses that signed universal `pinpoint-android-4.0.0.apk`; the Gradle debug arm64 APK remains the local device build.

## 7. iOS

The iOS target shares `src/` through `cfg(target_os)` and is packaged with `cargo-xcodebuild`. It needs Xcode and the iOS Rust targets and is not verified in this environment.

## 8. Verification

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build --locked
cargo test --locked
cargo audit
```

- `tests/contract.rs` pins the wire contract; `tests/router_probe.rs` pins routes, authorization, headers and the security behaviors.
- Manual smoke: register two accounts, send and accept a friend request, start a share, publish, read the friend location, revoke it, then verify the friend location disappears.
- Never commit secrets or real user data; tests use fictional `@example.invalid` accounts.

## Release checklist

Use this for each release. The workflow `.github/workflows/release.yml` does the publishing; this
list is what has to be true before the merge.

1. On `Beta`, the verification commands above are green, and the Postgres tests have been run by hand (see `docs/TESTING.md`), because no CI job runs them.
2. Move the `[Unreleased]` entries of `CHANGELOG.md` under a new `## [X.Y.Z] - date` heading, and set `version` in `Cargo.toml` to `X.Y.Z`. That is the release commit, flagged `[RELEASE] vX.Y.Z`.
3. Check the version metadata: `pwsh -File scripts/check-release.ps1 -SkipHealth -SkipApk` must exit 0. Against a running server and a built APK, run it without the skip switches, with `-Base` and `-Apk`.
4. Open one pull request from `Beta` to `Alpha` with the `[RELEASE] vX.Y.Z` title, and merge it with a merge commit, not a squash.
4. Open one pull request from `Beta` to `main` with the `[RELEASE] vX.Y.Z` title, and merge it with a merge commit, not a squash.
5. The merge runs `release.yml`. It reads the version from `Cargo.toml`, builds and signs the Android APKs, runs `check-release.ps1 -Apk` against the APK it built, and tags `vX.Y.Z` and publishes the release when that version has no tag yet. A version that already has a tag publishes nothing. Do not tag by hand.
6. Check the release page: the assets, the notes and the version. The weekly browser checks run on their own schedule and are not part of the release gate.

## 9. Honest limitations

- Docker is not available in this environment, so the compose stack is reviewed but not executed here.
- No physical Android device or release keystore is available; the debug arm64 APK is the verified artifact.
- Vercel previews are rate-limited externally; merges are gated on the Rust CI job.
- iOS needs Xcode and is not verified.
- Postgres HA (streaming replica/Patroni) is beyond `docker-compose.yml`; `db-backup` is point-in-time only.
- A hosted Render deployment may lag the repository; redeploy manually after a merge.
