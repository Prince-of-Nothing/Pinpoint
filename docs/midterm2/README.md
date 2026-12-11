# Midterm 2 package

Everything needed for the Midterm 2 documentation, demo and presentation, built
from the live **v2.6.1** system.

> The report and the deck (`slides.html`, `Pinpoint-Midterm2.pdf`) describe **v3.0.1**. The other files (demo script, Q&A, handout, DAS deck) are the **v2.6.1 snapshot** and its live-run
> evidence; the Render site they use is suspended. Use `scripts/demo.ps1` instead (see `data/demo/demo-script.md`). See
> [release notes](../../RELEASE_NOTES.md) and the
> [evidence index](../evidence/README.md).

| File | What it is | Use |
|---|---|---|
| [`Midterm2-Report.md`](./Midterm2-Report.md) | Full report: problem, scope, architecture, consent/security, data, verification, limitations, next steps, traceability | Submit as the written documentation |
| `Midterm2-Report.pdf` (generated from [`Midterm2-Report.md`](./Midterm2-Report.md), not in git) | 15-page A4 PDF of the report (faculty format) | Submit or print |
| [`Demo-Script.md`](./Demo-Script.md) | Pre-flight, exact run of show, expected values, fallbacks, 3-minute cut, phone steps | Rehearse and run the live demo |
| [`Presentation.md`](./Presentation.md) | 13-slide outline with speaker notes, timing and Q&A preparation | Rehearse the talk |
| [`slides.html`](./slides.html) | Self-contained visual deck (dark Pinpoint theme, keyboard navigation, print to PDF) | Present or export to PDF |
| `Pinpoint-Midterm2.pdf` (generated from [`slides.html`](./slides.html), not in git) | 13-slide A4 landscape deck PDF | Present or keep as backup |
| [`Pinpoint-DAS.pptx`](https://github.com/Prince-of-Nothing/Pinpoint/releases/download/v3.0.0/Pinpoint-DAS.pptx) | DAS version of the 13-slide deck in the UTM 16:9 template (blue/white, PT Serif/PT Sans, UTM background) | Present in the DAS template |
| `Pinpoint-DAS.pdf` (exported from [`Pinpoint-DAS.pptx`](https://github.com/Prince-of-Nothing/Pinpoint/releases/download/v3.0.0/Pinpoint-DAS.pptx), not in git) | PDF export of the DAS deck | Backup or print |
| [`Design-Rationale.md`](./Design-Rationale.md) / `.pdf` | Why each stack choice was made, what was verified on 2 December and what is still open | Hand in with the report |
| [`Handout.md`](./Handout.md) | Two-page printable summary of scope, security, evidence and limits | Give to the examiner |
| [`Checklist.md`](./Checklist.md) | Pre-flight, accounts, phone, offline and evidence checklist | Tick before the defence |
| [`Q-and-A.md`](./Q-and-A.md) | 20 likely questions with verified/reported/not-built answers | Prepare for questions |
| [`Admin-Demo.md`](./Admin-Demo.md) | Admin promotion and verification runbook | Use only with the deployment DB |
| [`reviews/`](./reviews) | Deck QA, artifact, live security/a11y and fact-check evidence | Supporting evidence, not submitted prose |
| [`assets/`](https://github.com/Prince-of-Nothing/Pinpoint/releases/tag/v3.0.0) | Screenshots: login, desktop and mobile map, Today, notes, offline pack and native map/route; the native captures are current to 3.0.0 | Slides and report references |

## Quick start

Open the deck in a browser:

```powershell
start docs\midterm2\slides.html
```

- `→` / `←` / `PageDown` / `PageUp`: navigate
- `Home` / `End`: first / last slide
- `P` or **Print**: print to PDF (A4 landscape)
- The deck uses only local assets; no network is required.

## What is live

- App: run `powershell -ExecutionPolicy Bypass -File scripts/demo.ps1` and open http://127.0.0.1:8080 (v3.0.1). The Render site is suspended.
- Health: https://pinpoint-uj4y.onrender.com/health
- Release / APK: https://github.com/Prince-of-Nothing/Pinpoint/releases/tag/v2.6.1
- Source: https://github.com/Prince-of-Nothing/Pinpoint

## Before presenting

1. Warm the Render service and confirm `"version":"2.6.1"`.
2. Register two email accounts; pre-accept the friendship.
3. Choose a map and publish two points + one photo note in account A.
4. Run the route once (Chișinău → Bălți; expect 136.4 km / 2 h 04).
5. Install the 2.6.1 APK on the phone and open the Today tab once.
6. Read the **Known limits** slide and the demo fallbacks.

The demo uses real accounts registered on the live system. There are no seeded
users, demo pins or shared passwords in the repository.

## Rebuild the screenshots (optional)

The screenshots in `assets/` were captured from the live web app and the native
map harness on 18 November 2026. The UI checks live in
`%TEMP%\opencode\today-ui-check.mjs` and
`today-ui-live.mjs` on the author's machine; they are not committed because
they use a temporary Chrome profile and test accounts. The 9/9 and 7/7 numbers
are therefore reported manual runs, not reproducible from this repository.

## Admin note

The Admin tab is role-gated and there is no seeded admin. To demo it, promote an
already-registered account with the Render `DATABASE_URL`:

```powershell
$env:DATABASE_URL = "postgres://..."
cargo run --bin pinpoint-admin -- --promote-email owner@example.com
```

Do not project the Users table: it contains real email addresses.
