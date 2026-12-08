# Pinpoint — Troubleshooting Guide

This document covers common problems, their causes, and how to fix them.
If you meet an issue that is not listed here, read the message in the header bar first:
Pinpoint shows errors and notices there.

---

## 1. App Won't Start

### Symptom: "Cannot start: ..." or immediate exit

**Cause:** The backend URL is invalid or the API client cannot be created.

**Fix:**
1. Check that `--backend` points to a valid URL (e.g. `http://localhost:8000`). `--help` lists the options, and `--version` prints the version.
2. Plain HTTP is only allowed for loopback addresses (`localhost`,
   `127.0.0.1`, `::1`). Production backends require HTTPS.
3. If the backend is down, Pinpoint starts in **offline mode**. The map
   still works with demo locations, but publishing and sharing need a server.

### Symptom: Window opens but is blank or white

**Cause:** A graphics driver problem. The desktop window draws with OpenGL (eframe's `glow` backend).

**Fix:**
1. Update the graphics driver.
2. On Linux, install the Mesa OpenGL development package (`libgl1-mesa-dev` on Debian and Ubuntu).

---

## 2. Map Issues

### Symptom: No friend locations on the map

**Cause:** Either no friends have shared their location with you, or you're
in offline mode with demo data.

**Fix:**
1. Sign in to see real friend locations (if friends have shared with you).
2. Offline mode shows demo locations (Alice, Bob, Carol) around Chicago.
3. Check that friends have created active location shares with you.

### Symptom: Search returns no results

**Cause:** No internet connection, or Nominatim rate limit.

**Fix:**
1. Verify your internet connection.
2. Try a simpler query (e.g. "café" instead of "Italian restaurant near me").
3. Wait a moment and try again. Nominatim allows one request per second.

### Symptom: "Navigate" button does nothing

**Cause:** Your default browser is not configured, or pop-ups are blocked.

**Fix:**
1. Set a default browser in your OS settings.
2. Check if your browser blocked a pop-up and allow pop-ups for this app.
3. Try manually copying the URL from the error message (if shown).

---

## 3. Sign-In Issues

### Symptom: "Invalid email or password"

**Cause:** Incorrect credentials or account doesn't exist.

**Fix:**
1. Double-check your email and password.
2. If you don't have an account, click **Register** to create one.
3. Contact your administrator if your account was deactivated.

### Symptom: "Server accepted the credentials but issued no session cookie"

**Cause:** The backend is misconfigured or returning an unexpected response.

**Fix:**
1. Verify the backend URL is correct.
2. Contact the backend administrator. The server must issue a session cookie
   on a successful login.

### Symptom: Stuck on sign-in screen after clicking "Sign in"

**Cause:** Network request is slow or the server is not responding.

**Fix:**
1. Check your internet connection.
2. Verify the backend is running: `curl http://localhost:8000/health`. A healthy server answers with JSON that has a `status` field.
3. Try again. The request may have timed out.

---

## 4. Location Publishing Issues

### Symptom: "Publish" button does nothing

**Cause:** You're not signed in, or the coordinates are invalid.

**Fix:**
1. Sign in first. Publishing requires authentication.
2. Enter valid coordinates: latitude between -90 and 90, longitude between
   -180 and 180.
3. Check the error message in the header for details.

### Symptom: Published location doesn't appear on friends' maps

**Cause:** No active location share exists between you and your friend.

**Fix:**
1. Create a location share in the Sharing screen (requires an accepted
   friendship).
2. Ensure the share is active (not paused).
3. Ensure the friend has a `from_friend` or `mutual` share with you.

---

## 5. Friend Request Issues

### Symptom: Friend request sent but never received

**Cause:** The recipient hasn't accepted yet, or the email is wrong.

**Fix:**
1. Check **Sent Requests** in the Friends screen. If it shows
   "awaiting response", the recipient hasn't acted yet.
2. Verify the email address is correct.
3. Ask the recipient to check their **Received Requests**.

### Symptom: Can't accept/reject a request

**Cause:** You're not the recipient of the request, or you're not signed in.

**Fix:**
1. Sign in. You must be authenticated to respond to friend requests.
2. Only the receiver can accept or reject a request.
3. Check **Received Requests** in the Friends screen.

---

## 6. Location Sharing Issues

### Symptom: "Add an accepted friend first" when creating a share

**Cause:** You don't have any accepted friendships.

**Fix:**
1. Send a friend request and wait for it to be accepted.
2. Or ask someone to send you a request and accept it.

### Symptom: Share created but friend can't see your location

**Cause:** The share direction may be `from_friend` (you see them, not vice
versa), or the share is paused.

**Fix:**
1. Check the share direction. `to_friend` means they see you,
   `from_friend` means you see them, and `mutual` means both.
2. Ensure the share status is **ACTIVE** (not **PAUSED**).
3. Click **Resume** if the share is paused.

---

## 7. Build & Compile Issues (Developers)

### Symptom: `can't find crate for pinpoint_desktop` on a Windows debug build

**Cause:** the commit limit of the machine is too small for the default number of parallel
compile jobs. Windows then fails to map a library (`os error 1455`, "the paging file is too
small"), and Cargo reports the crate as missing. The same tree builds on Linux.

**Fix:** build with fewer jobs. The full gate passes that way on the development machine:

```powershell
$env:CARGO_BUILD_JOBS = "4"
cargo build --locked
```

If it still fails, enlarge the page file or close other memory-heavy programs (for example
a running Docker engine), then build again.

### Symptom: `linker 'link.exe' not found` (Windows)

**Cause:** Visual Studio Build Tools are not installed, or `link.exe` is not on `PATH`.

**Fix:**
1. Install Visual Studio Build Tools 2022 with the "Desktop development with
   C++" workload.
2. Open a "Developer PowerShell for VS 2022" and run `cargo` from it, so `link.exe` is on `PATH`.

### Symptom: `cargo clippy` fails with `dead_code` warnings

**Cause:** Unused fields or functions in the code.

**Fix:**
1. Run `cargo clippy --all-targets -- -D warnings` to see all warnings.
2. Fix each warning. The gate treats clippy warnings as errors.

### Symptom: `cargo fmt --check` fails

**Cause:** Code is not formatted according to rustfmt standards.

**Fix:**
1. Run `cargo fmt --all` to format all code.
2. Re-run `cargo fmt --all -- --check` to verify.

### Symptom: `cargo build --locked` fails with "the lock file needs to be updated"

**Cause:** `Cargo.toml` and `Cargo.lock` disagree. This happens after pulling a change that edits one
without the other, or when a dependency was added locally and the lock file was not committed.

**Fix:**
1. Check that the branch you pulled has the matching `Cargo.lock`.
2. Do not run `cargo update` to make the error go away. It changes every dependency that can move, and the change then has to be reviewed on its own.
3. Once the files match, run `cargo build --locked` and then `cargo test --locked`.

---

## 8. Docker & Container Issues

### Symptom: Docker engine returns 500 errors

**Cause:** Docker Desktop engine is unhealthy or WSL2 backend is not running.

**Fix:**
1. Start Docker Desktop from the Start menu and wait for it to initialize.
2. Run `docker context use default` to reset the context.
3. If WSL2 is not installed, run `wsl --install` (requires admin).
4. As a fallback, build and run natively without Docker (see `docs/DEPLOYMENT.md`, section 1).

### Symptom: Container can't reach the host backend

**Cause:** Wrong hostname for host-to-container communication.

**Fix:** From a container on Docker Desktop, use `http://host.docker.internal:8000` as the backend URL.
This applies to a client in a container that talks to a server on the host.

---

## 9. Data & Privacy Issues

### Symptom: I want to delete my data

**Cause:** Pinpoint stores the latest publish plus a private, owner-only trail retained for 7 days and pruned hourly.

**Fix:**
1. Location data: each publish overwrites the latest location. The private
   trail is retained for 7 days, pruned hourly, and is visible only to you.
2. Bookmarks are stored on the device only. Clear them from the app, or delete the file:
   - Desktop: `~/.pinpoint/bookmarks.json`
   - Android: the app's data is removed when the app is uninstalled
3. Account: delete it yourself in Profile & settings → Danger zone (native)
   or Account → Delete account (web). This erases the profile, shares, trail,
   notes, messages and sessions.

---

## 10. Getting Help

- Check the message in the app's header first.
- Review this troubleshooting guide.
- [`docs/SETUP.md`](SETUP.md) covers installation, and [`QUICKSTART.md`](../QUICKSTART.md) runs the server and client on one computer.
- [`docs/DEPLOYMENT.md`](DEPLOYMENT.md) covers running a server for other people, and [`docs/TESTING.md`](TESTING.md) covers the checks.
- For backend issues, contact your server administrator.
