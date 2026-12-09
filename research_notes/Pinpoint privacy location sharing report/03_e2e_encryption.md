# E2E encrypted 1:1 messaging: ECIES (Pinpoint) vs. Signal Protocol

## What is ECIES and how does it work for 1:1 messaging?

### Takeaway
ECIES (Elliptic Curve Integrated Encryption Scheme) is a hybrid public-key encryption scheme: the sender generates an ephemeral EC key, performs ECDH with the recipient's long-lived public key, derives symmetric keys via a KDF, and encrypts+authenticates the message. It is a single-shot "encrypt to a public key" primitive with no built-in key rotation, so compromise of the recipient's long-lived key exposes past ciphertexts (no forward secrecy).

### Cited Findings
- ECIES is a hybrid encryption scheme providing semantic security against chosen-plaintext and chosen-ciphertext adversaries, based on the computational Diffie-Hellman problem; standardized in ANSI X9.63, IEEE 1363a, ISO/IEC 18033-2, and SECG SEC-1, proposed by Victor Shoup (2001) — [Wikipedia: Integrated Encryption Scheme](https://en.wikipedia.org/wiki/ECIES)
- ECIES encryption: Alice gets Bob's public key KB=kB·G, generates random r, computes R=r·G and shared secret S=P_x where P=r·KB, derives kE||kM=KDF(S||S1), encrypts c=E(kE;m), computes tag d=MAC(kM;c||S2), outputs R||c||d — [Wikipedia: Integrated Encryption Scheme (formal description)](https://en.wikipedia.org/wiki/ECIES)
- ECIES decryption: Bob computes S=kB·R (same value), re-derives keys, verifies the MAC, then decrypts — [Wikipedia: Integrated Encryption Scheme](https://en.wikipedia.org/wiki/ECIES)
- ECIES provides no sender authentication: "This scheme does nothing to stop anyone from pretending to be Alice" — [Wikipedia: Integrated Encryption Scheme](https://en.wikipedia.org/wiki/ECIES)
- Ephemeral-static ECDH (the ECIES pattern) gives no forward secrecy: compromising the recipient's long-lived private key allows decryption of recorded messages — [StackExchange: Value of ECDH with ECIES](https://security.stackexchange.com/questions/278933/value-of-ecdh-with-ecies); [Go ECIES pkg](https://pkg.go.dev/github.com/valargroup/vote-sdk/crypto/ecies)
- Pinpoint's adopted ECIES construction (ADR-0023): each account has a long-lived X25519 key and an Ed25519 signing key; per message the sender generates an ephemeral X25519 key, derives two AES-256-GCM keys via HKDF-SHA256 (recipient copy + sender copy), and signs the whole envelope with Ed25519; recipient verifies the Ed25519 signature before decrypting — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- Pinpoint primitives: `x25519-dalek`, `ed25519-dalek`, `hkdf`, `aes-gcm` (native Rust); JS/WASM equivalents for the web client — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md); [docs.rs x25519-dalek](https://doc.dalek.rs/x25519_dalek/index.html); [docs.rs ed25519-dalek](https://docs.rs/ed25519-dalek/)

### Inferences
- ECIES suits Pinpoint's MVP because it maps to "encrypt a message to a friend's public key" with audited, MIT-licensed RustCrypto primitives and no stateful ratchet to implement by hand (ADR-0023 rejects a home-grown Double Ratchet as unacceptable crypto risk).
- Because the same long-lived X25519 key decrypts every message to that account, ECIES gives confidentiality against the server but not forward secrecy against key compromise — this is an explicit, accepted limit in ADR-0023.

### Gaps
- Concrete safety-fingerprint computation for Pinpoint (which bytes are hashed, encoding) beyond "client shows a safety fingerprint; recipient verifies Ed25519 signature" — ADR-0023 does not specify the hash/encoding.
- ECIES KDF/MAC/cipher suite exactly chosen by Pinpoint beyond "HKDF-SHA256 + AES-256-GCM + Ed25519" (e.g. whether an ANSI-X9.63-KDF or MAC is used) is not specified in ADR-0023.

## What is the Signal Protocol (X3DH + Double Ratchet) and what security properties does it provide?

### Takeaway
The Signal Protocol layers X3DH (asynchronous key agreement establishing an initial shared secret using identity keys, signed/one-time prekeys, and triple/triple-plus-one Diffie-Hellman) with the Double Ratchet (per-message symmetric key derivation plus periodic Diffie-Hellman ratchet steps). It provides forward secrecy, cryptographic deniability, break-in recovery (post-compromise security), and mutual authentication — but only if users authenticate identity keys (safety numbers) to prevent man-in-the-middle.

### Cited Findings
- Signal Protocol = X3DH key agreement + Double Ratchet algorithm — [Signal X3DH spec](https://signal.org/docs/specifications/x3dh/); [Signal Double Ratchet spec](https://signal.org/docs/specifications/doubleratchet/)
- X3DH establishes a shared secret between two parties who mutually authenticate based on public keys; designed for asynchronous settings where one party is offline and has published data to a server — [Signal X3DH spec §1](https://signal.org/docs/specifications/x3dh/)
- X3DH keys: identity key (IK), signed prekey (SPK, rotated periodically), one-time prekeys (OPK, single-use, deleted after use); Alice generates ephemeral key (EK) per run — [Signal X3DH spec §2.4](https://signal.org/docs/specifications/x3dh/)
- X3DH shared secret: SK = KDF(DH1||DH2||DH3 [||DH4]) where DH1=DH(IKA,SPKB), DH2=DH(EKA,IKB), DH3=DH(EKA,SPKB), DH4=DH(EKA,OPKB) if a one-time prekey is used — [Signal X3DH spec §3.3](https://signal.org/docs/specifications/x3dh/)
- X3DH security split: DH1 and DH2 provide mutual authentication; DH3 and DH4 provide forward secrecy — [Signal X3DH spec §3.3](https://signal.org/docs/specifications/x3dh/)
- X3DH provides forward secrecy and cryptographic deniability — [Signal X3DH spec §1](https://signal.org/docs/specifications/x3dh/)
- Double Ratchet: parties derive new keys for every message so earlier keys cannot be calculated from later ones; each message carries a Diffie-Hellman public value; DH outputs are mixed into derived keys — [Signal Double Ratchet spec §1](https://signal.org/docs/specifications/doubleratchet/)
- Double Ratchet KDF chain properties: forward security (past keys appear random if the KDF key is later learned) and break-in recovery (future keys appear random after compromise if future inputs add entropy) — [Signal Double Ratchet spec §2.1](https://signal.org/docs/specifications/doubleratchet/)
- Double Ratchet DH ratchet: a brief compromise of a ratchet private key is healed when that key pair is replaced and a new DH output unknown to the attacker is mixed in — [Signal Double Ratchet spec §2.3](https://signal.org/docs/specifications/doubleratchet/)
- Signal authenticates via identity key comparison (fingerprint/safety number); without authentication there is no cryptographic guarantee of who you communicate with (MITM) — [Signal X3DH spec §4.1](https://signal.org/docs/specifications/x3dh/)
- Compromise of an identity private key allows impersonation; compromise of prekey keys affects older/newer session keys depending on whether one-time prekeys were used and deleted — [Signal X3DH spec §4.6](https://signal.org/docs/specifications/x3dh/)

### Inferences
- The Double Ratchet's per-message keys + DH ratchet steps are what deliver post-compromise security: an attacker who steals state can only decrypt until the next DH ratchet step introduces fresh entropy unknown to them.
- X3DH's prekey model is what lets Signal send the first message to an offline recipient asynchronously — something ECIES-to-a-static-key can also do, but without forward secrecy on that first message.

### Gaps
- Formal security proof / academic citation (e.g. Alwen et al. "The Double Ratchet: Security notions, proofs, and modularization for the Signal protocol") — not fetched; the Signal spec is the primary source used here.
- Exact default prekey rotation interval and one-time prekey queue size in production Signal clients — not specified in the spec; treated as deployment detail.

## Key differences: ECIES vs. Signal Protocol (forward secrecy, key rotation, multi-device)

### Takeaway
ECIES is a static-recipient, encrypt-to-public-key scheme with no forward secrecy and one key bundle per account; Signal is a stateful, ratcheting protocol with per-message keys, periodic prekey rotation, forward secrecy, and post-compromise security. Pinpoint accepts these limits deliberately (MIT license, no hand-rolled ratchet), and treats multi-device as future work.

### Cited Findings
- Forward secrecy: Pinpoint ADR-0023 states "No double ratchet. A stolen long-lived private key can decrypt past messages; this is not Signal-grade forward secrecy" — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- ECIES (ephemeral-static ECDH) gives no forward secrecy in the direction of the static key holder — compromising Bob's long-lived key decrypts past recorded messages — [StackExchange: Value of ECDH with ECIES](https://security.stackexchange.com/questions/278933/value-of-ecdh-with-ecies)
- Signal X3DH + Double Ratchet gives forward secrecy via ephemeral keys, one-time prekeys (deleted after use), and per-message DH ratchet steps — [Signal X3DH spec](https://signal.org/docs/specifications/x3dh/); [Signal Double Ratchet spec](https://signal.org/docs/specifications/doubleratchet/)
- Key rotation: Pinpoint uses one key bundle per account; signing in on a new device rotates the key; older messages remain readable only on the old device — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- Key rotation: Signal rotates signed prekeys periodically (e.g. weekly/monthly per spec example) and consumes/deletes one-time prekeys — [Signal X3DH spec §3.2](https://signal.org/docs/specifications/x3dh/)
- Multi-device: Pinpoint multi-device fan-out is future work — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- Multi-device: ADR-0023 describes the full Signal Protocol as including "prekeys, multi-device, sealed sender" as a separate product scope — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- Pinpoint scope: text only; no groups, attachments, calls, push notifications, typing indicators, disappearing messages — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)

### Inferences
- Migrating Pinpoint from ECIES to Signal-grade security would be a protocol replacement, not a UI change (ADR-0023 consequence), because ECIES has no ratchet state to extend.
- ECIES's lack of forward secrecy is tolerable for Pinpoint's threat model only if long-lived key compromise is considered unlikely/acceptable; it is not tolerable against a determined adversary exfiltrating device keys.

### Gaps
- Quantitative comparison (message size, handshake latency, CPU cost) of ECIES vs. Signal for Pinpoint's workload — no data gathered; mark as gap.
- Detailed mechanics of Signal's linked-device multi-device encryption (how history keys are shared) — no primary source fetched; mark as gap.

## Safety numbers / safety fingerprints: computation and verification

### Takeaway
A safety number is a per-conversation fingerprint of the conversation's identity keys, used to authenticate the remote party and detect man-in-the-middle attacks (including key-substitution after compromise or reinstall). Signal computes it as a sorted concatenation of two 30-digit numeric fingerprints, compared directly or via a single QR-code scan. Pinpoint shows a safety fingerprint (Ed25519 identity key) that the recipient verifies against the message signature before decrypting.

### Cited Findings
- Signal safety number is per-conversation (not per-user), simplifying verification to one comparison / one QR scan — [Signal blog: Safety number updates](https://signal.org/blog/safety-number-updates/)
- Signal safety number format is a sorted concatenation of two 30-digit individual numeric fingerprints (one per party's identity key); advanced users can split them — [Signal blog: Safety number updates](https://signal.org/blog/safety-number-updates/)
- Numeric encoding uses base-10 digits in 12 groups of 5 digits, localizable across alphabets — [Signal blog: Safety number updates](https://signal.org/blog/safety-number-updates/)
- Verifying a safety number verifies the public key(s) messages are encrypted to, preventing MITM — [Signal support: Safety numbers](https://support.signal.org/hc/en-us/articles/360007060632-What-is-a-safety-number-and-why-do-I-see-that-it-changed)
- Signal QR codes contain only the safety numbers (identifiers removed after a privacy incident where screenshots published embedded phone numbers) — [Signal blog: Safety number updates](https://signal.org/blog/safety-number-updates/)
- Signal supports advisory vs manual-approval modes for safety-number (key-change) notifications — [Signal blog: Safety number updates](https://signal.org/blog/safety-number-updates/)
- X3DH §4.1: before/after key agreement, parties may compare identity public keys via authenticated channel (manual fingerprint compare or QR scan); without it there is no cryptographic guarantee of identity — [Signal X3DH spec §4.1](https://signal.org/docs/specifications/x3dh/)
- Pinpoint: client shows a safety fingerprint; recipient verifies sender's Ed25519 signature before decrypting — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- Signal safety number is a hash containing both the public key and a phone number (to strengthen against precomputation and unknown-key-share attacks); publishing old-style fingerprint + new-style safety number for the same install could leak phone number via brute-force — [Signal blog: Safety number updates (update 11/19)](https://signal.org/blog/safety-number-updates/)

### Inferences
- Safety numbers address the authentication gap that both X3DH and ECIES have: neither encrypt-to-public-key scheme authenticates the sender out of the box, so out-of-band fingerprint comparison is required to bind keys to identities.
- Pinpoint's Ed25519-signed envelope gives sender authentication cryptographically, but only if the recipient has previously authenticated the sender's Ed25519 key via the safety fingerprint — the fingerprint is the trust anchor.

### Gaps
- Pinpoint's exact safety-fingerprint algorithm (hash function, encoding, per-conversation vs per-device) is not specified beyond ADR-0023's "client shows a safety fingerprint."
- No data on user verification rates or effectiveness of safety-number verification in the wild.

## Metadata visible to the server in E2E messaging systems

### Takeaway
End-to-end encryption hides message content, not metadata. In Pinpoint the server sees sender, recipient, timestamp, and size by design. In Signal, the server learns the recipient (needed for delivery) and historically the sender via TLS authentication; Signal's sealed sender encrypts the envelope so the service can deliver without learning the sender, using delivery tokens for abuse prevention. Read-receipt visibility was not sourced.

### Cited Findings
- Pinpoint ADR-0023 explicit limit: "Metadata is visible to the server: sender, recipient, timestamp, size"; the server stores opaque envelopes and public bundles only and enforces friendship + rate limits — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- Signal service by design does not store contacts, social graph, conversation list, location, avatar, profile name, group memberships, group titles, or group avatars — [Signal blog: Sealed sender](https://signal.org/blog/sealed-sender/)
- Traditional Signal message: service needs recipient for delivery; sender authenticated via TLS connection so service knows who sent it — [Signal blog: Sealed sender](https://signal.org/blog/sealed-sender/)
- Sealed sender: envelope (sender certificate + message ciphertext) encrypted to recipient's identity key; delivered with recipient's delivery token without the client authenticating, so the service does not learn the sender — [Signal blog: Sealed sender](https://signal.org/blog/sealed-sender/)
- Sealed sender sender certificate contains phone number, public identity key, expiration timestamp; delivery token is a 96-bit value derived from the user's profile key — [Signal blog: Sealed sender](https://signal.org/blog/sealed-sender/)
- Sealed sender is restricted to contacts who have shared profile keys (abuse protection); optional setting allows sealed sender from non-contacts at increased abuse risk — [Signal blog: Sealed sender](https://signal.org/blog/sealed-sender/)
- Signal's ongoing metadata work: traffic correlation via timing attacks and IP addresses — [Signal blog: Sealed sender](https://signal.org/blog/sealed-sender/)
- ECIES/Pinpoint server cannot forge a message that verifies under the sender's Ed25519 key and never sees plaintext — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)

### Inferences
- Pinpoint's metadata footprint (sender, recipient, timestamp, size) is a superset of what sealed-sender Signal hides (sender), because Pinpoint needs sender for its friend-enforcement/rate-limiting model and does not implement sealed sender.
- Neither system hides traffic metadata (timing, packet size, IP) from the network/transport layer; E2E only protects payload and, optionally, sender identity at the application layer.

### Gaps
- Whether Signal read receipts are end-to-end encrypted or server-visible — no source found; mark as gap.
- Whether Pinpoint read receipts/typing indicators exist at all — ADR-0023 scopes them out (text only), so likely N/A; mark as out of scope rather than gap.
- Quantitative metadata retention comparison (Pinpoint vs Signal server logs) — no data.

## Licensing considerations (libsignal AGPL-3.0 vs. MIT/RustCrypto)

### Takeaway
Signal's libsignal is AGPL-3.0 (network copyleft), which Pinpoint's MIT-licensed codebase cannot link without changing the combined work's license; Pinpoint therefore implements ECIES with MIT/Apache-style RustCrypto primitives (x25519-dalek, ed25519-dalek, hkdf, aes-gcm). A Signal-grade upgrade would require a clean-room reimplementation or license change, not just linking libsignal.

### Cited Findings
- libsignal-service-java licensed under AGPLv3 (Copyright 2013-2016 Open Whisper Systems) — [GitHub signalapp/libsignal-service-java LICENSE](https://github.com/signalapp/libsignal-service-java)
- libsignal sources are AGPL-3.0-only; using it requires the dependent software to be published under the same license — [pkg.go.dev libsignal-service-go](https://pkg.go.dev/github.com/GoCodeAlone/libsignal-service-go@v0.6.0); [softwaremill: Can You Self-Host Signal Server](https://softwaremill.com/can-you-self-host-the-signal-server/)
- AGPL-3.0 is network copyleft: modified versions used over a network (hosted service) must offer source to users — [hysenlabs libsignal overview](https://hysenlabs.com/projects/signalapp-libsignal)
- Pinpoint ADR-0023: "Signal's libsignal is AGPL-3.0, while this repository is MIT, so linking it would change the licence of the combined work" — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- Pinpoint ADR-0023 consequence: "Messaging can ship under the MIT licence with RustCrypto primitives" — [Pinpoint ADR-0023](file:///C:/Users/Dinusauuuur/Desktop/git/Pinpoint/docs/adr/0023-e2e-messages-ecies.md)
- RustCrypto crates exist for x25519-dalek, ed25519-dalek, hkdf, aes-gcm (docs.rs) — [docs.rs x25519-dalek](https://doc.dalek.rs/x25519_dalek/index.html); [docs.rs ed25519-dalek](https://docs.rs/ed25519-dalek/); [docs.rs ecies_ed25519](https://docs.rs/ecies-ed25519/)
- Signal relicensed libsignal-protocol-c with an additional permission for some use cases — [Signal blog: License update](https://signal.org/blog/license-update)

### Inferences
- The AGPL-3.0 license is a decisive architectural factor for Pinpoint, not a minor detail: it ruled out libsignal outright and motivated the ECIES decision in ADR-0023.
- If Pinpoint later wants Signal-grade security, options are (a) clean-room Rust reimplementation of X3DH+Double Ratchet under MIT, or (b) relicense the project — both are non-trivial; ADR-0023 frames it as a future protocol replacement.

### Gaps
- Exact license text of each RustCrypto crate used (x25519-dalek, ed25519-dalek, hkdf, aes-gcm) — docs.rs confirms crate existence but license not verified in this research; verify on crates.io/docs.rs before shipping.
- Whether Signal's license update / additional permission would ever cover Pinpoint's use — no evidence; treat libsignal as AGPL-3.0-only.
