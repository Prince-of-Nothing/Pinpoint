# Security Policy

Pinpoint is a privacy-first location-sharing app. Security is thesis-mandated
and enforced server-side only.

## Reporting a vulnerability

**Do not open a public issue for a security bug.** Report it privately instead:

1. Open the repository's **Security** tab and choose **Report a vulnerability**, or
   go directly to <https://github.com/Prince-of-Nothing/Pinpoint/security/advisories/new>.
2. Include a description, the steps to reproduce, and the impact.
3. Reproduce only against your own local instance or the demo seed accounts. Never
   access, change or test with another person's account or data.

We aim to acknowledge a report within 72 hours, and to ship a fix or mitigation
within 30 days for critical issues. Details stay private until a fix is released.
This is an academic project without a paid bounty; credit is offered in the
acknowledgments instead.

## Supported versions

Only the latest release on `Alpha` (currently 3.1.1) receives security fixes.
`Beta` is the development branch and is not a supported release.

## Security controls

- Transport: plain HTTP only for loopback (ADR-0006); production requires HTTPS.
- Auth: Argon2id password hashes (legacy PBKDF2 hashes are re-hashed at the next
  sign-in), TOTP MFA with replay protection.
- Consent: directional shares (to_friend/from_friend/mutual) with precision and
  expiry, enforced server-side. Friend coordinates are never sent to OSM services.
- DB: per-service least-privilege roles, foreign keys, and typed migrations.
- No trackers, no analytics, no advertising SDKs.

## Known limitations (design-only)

- Location data is not end-to-end encrypted. Messages are. OS keychain integration
  is pending, so a file fallback is used.
- ZAP active scan pending.
- Tiles require a free `CARTO_API_KEY` for live 200s.

See [`docs/SECURITY.md`](docs/SECURITY.md) for the security model, and
`docs/security/` for the full threat model (STRIDE/DREAD/PASTA) and the
incident-response plan.
