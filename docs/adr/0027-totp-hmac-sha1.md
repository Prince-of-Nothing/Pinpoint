# 0027. TOTP Uses HMAC-SHA1 for Authenticator App Compatibility

Date: 2026-11-29

## Status

Accepted. Changes the TOTP algorithm first described in the MFA work
(`src/security/mfa.rs`) and in `docs/SECURITY.md`.

## Context

Pinpoint enrols two-factor authentication with an `otpauth://` URI and a
6-digit code, in the RFC 6238 style. The server computed the code with
HMAC-SHA256 and advertised `algorithm=SHA256` in the URI.

RFC 6238 defines HMAC-SHA1 as the default, and most authenticator apps
(Google Authenticator and similar) implement only SHA-1. They ignore the
`algorithm` parameter in the URI, so a code from those apps would never
match the server's SHA-256 code. Enrolment would look successful, and every
sign-in would be refused.

Two-factor enrolment could not be completed on Beta before this change, so no
account depends on the SHA-256 codes.

## Decision

The server computes TOTP codes with HMAC-SHA1, using the RFC 4226 dynamic
truncation over the 20-byte digest, 6 digits and a 30-second step. The
`otpauth://` URI states `algorithm=SHA1&digits=6&period=30` explicitly.

The replay guard (`mfa_last_step`), the ±1 step drift window and the
constant-time comparison are unchanged.

Tests pin the RFC 4226 Appendix D vectors (secret `12345678901234567890`),
so the implementation is checked against the standard and not against
itself.

## Consequences

- Authenticator apps that follow RFC 6238 can enrol and sign in.
- SHA-1 is not used here for collision resistance. HMAC-SHA1 remains secure
  as a MAC, and RFC 6238 specifies it.
- The `sha1` crate is added as a direct dependency.
- Any account that enrolled SHA-256 codes before this change must enrol
  again. No such account exists on Beta, because enrolment was failing.
