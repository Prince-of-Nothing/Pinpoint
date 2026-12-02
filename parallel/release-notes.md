# Pinpoint release notes — Beta to main

This release brings Pinpoint's account and security work from Beta into main. `origin/main` already contains the release merge `5d895d0` (`9776132` + Beta `5a8954f`), so this note describes the net user-facing change that merge delivers. Beta's only later commit, `df209f9`, syncs dependency bumps and adds no user-facing change. The 96-commit figure from the older local `main` includes history main already had; the fresh clone shows 70 non-merge commits in the release range, 51 of which leave no net change in the release tree.

## New

- **Choose your own username.** Every account still starts with a generated name such as `calm-otter-42`, but Account now lets you pick a unique name of 3–24 characters using letters, numbers and single hyphens. Names ending in a number stay reserved for generated handles.
- **Turn two-factor sign-in on or off from the web app.** Account shows whether two-factor is active, walks you through adding the key to an authenticator app, confirms a six-digit code, and lets you turn it off with a current code.
- **Change your email with a verification step.** Account now has a Change email form: enter the new address and current password (plus an authenticator code when two-factor is on), then enter the six-digit code sent to the new address. The address changes only after that code is accepted. The option is available when the server has outgoing mail configured.

## Improved

- **Your chosen username follows you everywhere.** Friend lists, friend requests and chat threads show your current name instead of the generated handle.
- **Two-factor sign-in works across a multi-server deployment.** Setup, disabling and code checks are shared, so they apply immediately no matter which server handles the request, and a code cannot be used twice.
- **Authenticator apps accept Pinpoint's codes.** The app now uses the standard six-digit, 30-second authenticator profile.
- **A mistyped authenticator code no longer signs you out.** The web app keeps the two-factor screen open so you can try again.
- **Email changes have clear guardrails.** The code expires after 15 minutes, five wrong tries cancel it, another code cannot be requested within a minute, and the response does not reveal whether the new address already has an account.
- **New accounts work immediately.** A session for an account created moments ago is accepted by friends and location services without waiting for a refresh.
- **Recovery codes work once, even on multi-server deployments.** Using a code rotates it immediately, so the same code cannot be replayed on another server.
- **Sessions expire on schedule again.** A session loaded from the database now honors the configured idle and maximum lifetime instead of living indefinitely.

## Fixed

- **Anonymous sign-up no longer creates a session for an account the database does not hold.** If the account cannot be stored, you get an error and no session.
- **Photo notes must be real images.** An upload labelled JPEG or PNG is decoded and checked against the file signature, so arbitrary bytes are refused.
- **The HTTPS redirect keeps your public port.** A gateway mapped to a port other than 443 now redirects clients to the port that actually answers.
- **The Docker stack can start.** Every service that needs the data-encryption key now receives it, so `docker compose up` no longer stops on missing configuration.
- **Docker sign-in works for every service.** The shared session table is granted to the services that read it, so friends and locations load instead of failing.

## Needs clarification

None. Every commit in the release range had a clear purpose or was internal-only.

## Excluded as internal

- **8 commits** are internal-only: tests, CI, documentation, build/config examples, helper scripts and one unenforced security check.
- **51 older Beta commits** have no net change in the release tree: their content is already on main or was superseded, so they add no user-visible outcome here.
- The remaining **11 commits** produce the 16 bullets above; some touch several user-facing areas.

## Sources

- Clone: `C:\Users\Dinusauuuur\AppData\Local\Temp\opencode\pinpoint-release-clone`, made with `git clone --filter=blob:none --no-checkout https://github.com/Prince-of-Nothing/Pinpoint.git`. Never checked out.
- At clone time `origin/main` already contained the release merge `5d895d0`, so a literal `main..Beta` was one commit (`df209f9`). The notes therefore use the release merge's first parent `9776132` and second parent `5a8954f`: the 70 non-merge commits the release brings. `df209f9` only merges main's dependency bumps back into Beta.
- Count check: the clone shows 72 commits (70 non-merge) between main's pre-merge tip `9776132` and the release tip `5a8954f`, not the 96 named at dispatch. The 96 came from the stale local `main` (`09d81dda`), which predates the release merge and still counts commits that are already on `origin/main`.
- Commands used:
  - `git log --no-merges --date=short --format="%h %ad %s" 9776132..origin/Beta`
  - `git diff --stat 9776132 5a8954f` and `git diff --name-status 9776132 5a8954f`
  - `git show -s --format=full <sha>` for commit bodies
  - `git show origin/Beta:CHANGELOG.md` and `git show origin/Beta:RELEASE_NOTES.md`
  - `git show <sha>:<path>` and `git diff` for the files touched by the release
- The shared checkout was not modified; this file was the only file created.
