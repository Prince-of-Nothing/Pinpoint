#!/usr/bin/env bash
# Start Pinpoint on Linux or macOS with one command: a local server with demo
# accounts (in memory, lost when it stops) and the desktop app.
#
#   ./scripts/start.sh
#
# If you have saved a server address in the app (or set PINPOINT_BACKEND), the app
# opens against that server and no demo server is started.
#
# The server stops when the app closes. If a server already answers on the port,
# the script uses it and creates no accounts.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
base="http://127.0.0.1:8000"
server=""

finish() {
    code=$?
    [ -n "$server" ] && kill "$server" 2>/dev/null || true
    # A double-clicked terminal closes with the script: keep an error readable.
    if [ "$code" -ne 0 ] && [ -t 0 ]; then
        read -r -p "Pinpoint could not start. Press Enter to close." || true
    fi
}
trap finish EXIT

# The server you chose wins over the demo one.
chosen="${PINPOINT_BACKEND:-}"
prefs="$HOME/.pinpoint/prefs.json"
if [ -z "$chosen" ] && [ -f "$prefs" ]; then
    chosen=$(python3 -I -c 'import json, sys
print(str(json.load(open(sys.argv[1])).get("server_url") or "").strip())' "$prefs" 2>/dev/null || true)
fi
if [ -n "$chosen" ]; then
    echo "Opening Pinpoint with your server: $chosen"
    cargo build --locked --bin pinpoint-desktop
    target/debug/pinpoint-desktop "$@"
    exit
fi

echo "Building Pinpoint (the first run can take 20 minutes)..."
cargo build --locked --bin pinpoint-server --bin pinpoint-desktop

if curl -fsS --max-time 2 "$base/health" >/dev/null 2>&1; then
    echo "Using the server already running on $base."
else
    mkdir -p data/demo
    env -u DATABASE_URL -u DATA_ENCRYPTION_KEY BIND_ADDR=127.0.0.1:8000 \
        target/debug/pinpoint-server >data/demo/server.log 2>&1 &
    server=$!
    for _ in $(seq 1 60); do
        curl -fsS --max-time 2 "$base/health" >/dev/null 2>&1 && break
        kill -0 "$server" 2>/dev/null || break
        sleep 0.5
    done
    if ! kill -0 "$server" 2>/dev/null || ! curl -fsS --max-time 2 "$base/health" >/dev/null; then
        echo "The server did not start. See data/demo/server.log."
        exit 1
    fi

    # Demo-only credentials for this throwaway server; they protect nothing real.
    python3 -I - "$base" <<'PY'
import http.cookiejar, json, sys, urllib.error, urllib.request

base = sys.argv[1] + "/api/v1"
password = "Demo-Pass!2026"

class Person:
    def __init__(self, email, name):
        self.web = urllib.request.build_opener(
            urllib.request.ProxyHandler({}),
            urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()),
        )
        self.csrf = ""
        try:
            self.call("/auth/register", {"email": email, "password": password, "full_name": name})
        except urllib.error.HTTPError:
            pass  # Already registered; signing in decides.
        login = self.call("/auth/login", {"email": email, "password": password})
        self.csrf, self.user = login["csrf_token"], login["user"]

    def call(self, path, body=None):
        request = urllib.request.Request(
            base + path,
            data=None if body is None else json.dumps(body).encode(),
            headers={"Content-Type": "application/json", "X-CSRF-Token": self.csrf},
        )
        with self.web.open(request, timeout=10) as reply:
            return json.loads(reply.read() or b"null")

alice = Person("demo-alice@example.com", "Alice Demo")
for email, name in (("demo-bob@example.com", "Bob Demo"), ("demo-carol@example.com", "Carol Demo")):
    friend = Person(email, name)
    alice.call("/friendships/", {"receiver_username": friend.user["username"]})
    for request in friend.call("/friendships/"):
        if request["status"] == "pending" and request["receiver_id"] == friend.user["id"]:
            friend.call(f"/friendships/{request['id']}/respond", {"action": "accept"})
PY
    echo
    echo "Sign in with:  demo-alice@example.com   password: Demo-Pass!2026"
    echo "(also demo-bob@example.com and demo-carol@example.com, same password)"
fi

echo "The browser version is at $base/"
target/debug/pinpoint-desktop --backend "$base" "$@"
