# Pinpoint — Quick Start

Pinpoint shares locations between friends with explicit, revocable consent: precision,
expiry and pause are chosen by the person who shares, and the server enforces them.

This guide runs the server and the desktop client on one computer. To let friends reach a
server over the internet, read [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md) first. Plain HTTP is
allowed only on loopback addresses (ADR-0006), so anything else needs HTTPS.

## What you need

- Rust with cargo. Install it from <https://rustup.rs> and check with `cargo --version`.
- For the demo script: Windows and PowerShell. Other systems can run the server directly (step 2).
- Optional, for the full stack: Docker (step 5).

## 1. Get the code

```powershell
git clone https://github.com/Prince-of-Nothing/Pinpoint.git
cd Pinpoint
```

## 2. Start the server

```powershell
cargo run --bin pinpoint-server
```

The server listens on `http://127.0.0.1:8000`. `BIND_ADDR` changes the address. Without
`DATABASE_URL` it keeps everything in memory, so a restart loses the data, and it creates no
accounts. Open <http://127.0.0.1:8000/> in a browser to use the web client, then register.

Check that it is up:

```powershell
Invoke-RestMethod http://127.0.0.1:8000/health
```

The reply is JSON with `status`, `version`, `mode` and `database`. In memory mode `database`
says `not configured`. If the database is set and unreachable, the reply is 503.

## 3. Or start with demo accounts (Windows)

```powershell
powershell -ExecutionPolicy Bypass -File scripts/demo.ps1
```

The script starts the server on `127.0.0.1:8080` in memory, creates three demo accounts
(Alice, Bob and Carol, with Alice friends with both), prints the password, and opens the web
client. Stop the server with `Stop-Process -Name pinpoint-server`. The demo accounts are for
local use only.

## Linux and macOS: one command

```bash
./scripts/start.sh
```

It builds, starts the server on `127.0.0.1:8000` in memory with the demo accounts, prints
their password, and opens the desktop app. The server stops when the app closes. On a Linux
desktop you can double-click `Start Pinpoint.desktop` instead. If you have saved a server
address in the app, or set `PINPOINT_BACKEND`, it opens against that server and starts no demo.

## 4. Open the desktop client

In a second terminal, from the same folder:

```powershell
cargo run -- --backend http://127.0.0.1:8000
```

`cargo run` starts `pinpoint-desktop`, the default binary. `--help` lists the options and
`--version` prints the version. The client shows the map and offers place search, routing,
bookmarks and offline map packs.

## 5. The full stack with Docker (optional)

Copy `.env.example` to `.env` and fill in the values the file marks as required. Then:

```powershell
docker compose up --build -d
```

The first boot has manual steps: the least-privilege grants and the cross-domain keys are
applied by hand, as the database superuser. [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md) has
the full sequence, the HTTPS gateway and the backup steps.

## 6. Other devices

A phone or a friend's computer cannot reach your loopback server over plain HTTP, and the apps
refuse plain HTTP to any other address. Use the compose stack behind its HTTPS gateway (step 5).
Do not open port 8000 on your router. For the Android app, see the Android section of the
[README](README.md#android-rust-apk).

## 7. Check your changes

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build --locked
cargo test --locked
```

[`docs/TESTING.md`](docs/TESTING.md) lists every test layer, including the ones that need extra
setup. Scratch output goes under `data/`, which git ignores.

## Security notes

- Plain HTTP is allowed only on loopback (ADR-0006).
- Passwords are hashed with Argon2id. Sessions are opaque, and every state-changing request
  needs the CSRF token.
- Private notes are encrypted at rest. With a database, the server refuses to start without
  `DATA_ENCRYPTION_KEY`.
- The privacy policy at `/privacy` (source: [`web/privacy.html`](web/privacy.html)) and
  [`docs/PRIVACY.md`](docs/PRIVACY.md) say what is stored and for how long.

## Getting help

- [`docs/TROUBLESHOOTING.md`](docs/TROUBLESHOOTING.md)
- [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md), [`docs/TESTING.md`](docs/TESTING.md), [`docs/PRIVACY.md`](docs/PRIVACY.md)
- [`README.md`](README.md), [`RELEASE_NOTES.md`](RELEASE_NOTES.md), [`CONTRIBUTING.md`](CONTRIBUTING.md), [`CHANGELOG.md`](CHANGELOG.md)

## License

MIT. See [`LICENSE`](LICENSE).
