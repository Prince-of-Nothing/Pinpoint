# Plan: end-to-end encrypted location sharing

Status: plan only, 2026-12-02. Nothing is built. The owner decides whether and
when to build it, and an ADR must be written before any code (AGENTS.md:
architecture-significant changes need an ADR in the same change).

## Where things stand

- Messages are end to end encrypted (X25519, Ed25519, AES-256-GCM; ADR-0023,
  `docs/messaging.md`). The server stores ciphertext only.
- Locations are not. The hosted build stores each user's latest location on the
  server, because the server enforces each share's direction, precision and
  expiry (`docs/PRIVACY.md`). The README now says this plainly.

## The tension

Server-side enforcement needs the server to read the location. End-to-end
encryption means it cannot. So moving locations to E2E means moving the
enforcement to the sender, or to the recipient's client. Those are different
trust statements, and the owner has to choose which one to make.

## Design options

1. **Sender-side enforcement (recommended).** The sender's device applies the
   share's precision and expiry before encrypting, and encrypts one copy per
   recipient with the recipient's public key. The server stores ciphertext per
   recipient and deletes it on revoke or expiry, without reading it. Cost: the
   server can no longer check that precision was honoured. A malicious sender
   client could send more precision than granted. The server still sees who
   shares with whom, and when.
2. **Recipient-side enforcement.** The sender encrypts the exact location once
   and the recipient's client applies precision. Simpler for the sender, but a
   recipient can read more than they were granted. Not recommended.
3. **Group keys (MLS-style).** Strongest for many recipients and rotation, but
   a large protocol project. Out of scope for now.

## Keys

- Reuse the message identity key where it exists (`docs/messaging.md`): kept in
  the OS keychain natively, and as a non-extractable WebCrypto key on the web.
- Each share uses a fresh symmetric key, wrapped to the recipient's public key,
  so a revoked share's key can be discarded.
- Multi-device is not solved by messages today (one identity per device, per
  `docs/messaging.md`). Locations would have the same limit at first.

## What the server still sees

Who shares with whom, when a location was published, the ciphertext size, and
how often. It does not see coordinates, precision or the sharer's route.

## Steps once the owner approves

1. Write the ADR: the trust statement, the threat model, what moves and what
   the server keeps.
2. Keep server enforcement as the default until E2E ships, behind a setting.
3. Implement per-recipient encryption on native and web, with tests against
   known vectors, using the message code's primitives.
4. Add the revoke and expiry paths, with tests that the server deletes ciphertext
   for revoked or expired shares.
5. Update `docs/PRIVACY.md` and the README in the same change.

## Device check

Two devices, two accounts, and a revoke while the recipient is offline.
