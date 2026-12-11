# Alternative Secure Messaging Protocols vs Pinpoint's ECIES and Signal Protocol

## Key Question 1: What is the Matrix protocol (Olm, Megolm) and how does it handle E2E encryption, federation, and metadata?

### Takeaway
Matrix is an open, federated secure-messaging protocol whose E2EE is optional (per-room) and built on Olm (1:1 Double Ratchet) and Megolm (group ratchet). Federation replicates room history and metadata across every participating homeserver, so the server learns who talks to whom, when, and room state — E2EE protects only message bodies, not metadata.

### Cited Findings
- Matrix is an open, federated communication protocol maintained by the Matrix.org Foundation; homeservers exchange events via the Server-Server API, with no single org running the network. — [Matrix Specification](https://spec.matrix.org/latest/client-server-api/#server-discovery) and [ungovernable.tech Matrix KB](https://ungovernable.tech/kb/matrix)
- E2EE uses Olm for one-to-one (a Double Ratchet variant) and Megolm for group rooms; E2EE is enabled per-room and is not mandatory by default in the spec (Element enables it by default in DMs). — [Matrix Olm & Megolm spec](https://spec.matrix.org/v1.19/olm-megolm/) and [ungovernable.tech Matrix KB](https://ungovernable.tech/kb/matrix)
- Olm secures 1:1 channels with fresh keys derived for practically every message (forward secrecy); Megolm uses a single ratchet per room per sender device, distributing the ratchet state to every recipient device over Olm-encrypted to-device messages, then encrypting each room message with AES-256-CBC, truncated HMAC-SHA-256, and Ed25519 signatures. — [saferphone.to Olm/Megolm explainer](https://saferphone.to/en/blog/ende-zu-ende-verschluesselung-olm-megolm-matrix) and [Lupyd Matrix federation write-up](https://blogs.lupyd.com/blog/matrix-federation-what-every-server-stores)
- Megolm deliberately sacrifices per-message forward secrecy for group performance: one shared ratchet per room means compromising the current ratchet exposes future messages until rotation; it is a session-based (not per-message) group ratchet. — [Wire blog on Matrix vs EU privacy](https://wire.com/en/blog/matrix-not-safe-eu-data-privacy) and [ePrint 2023/1300 Matrix crypto analysis](https://eprint.iacr.org/2023/1300.pdf)
- Federation model: room history is replicated to every participating homeserver; each server stores the full room state (membership, names, topics) and sees senders, recipients, device IDs, timestamps, and IP addresses; E2EE hides message bodies only, not metadata. — [Lupyd Matrix federation write-up](https://blogs.lupyd.com/blog/matrix-federation-what-every-server-stores) and [Wire blog on Matrix vs EU privacy](https://wire.com/en/blog/matrix-not-safe-eu-data-privacy)
- Metadata leakage via federation: homeservers see who is in which room; Olm/Megolm do not natively conceal who is in a conversation, which devices are involved, or the communication graph. — [Wire blog on Matrix vs EU privacy](https://wire.com/en/blog/matrix-not-safe-eu-data-privacy) and [ungovernable.tech Matrix KB](https://ungovernable.tech/kb/matrix)
- Cross-signing provides device identity verification; server-side key backup (m.megolm_backup.v1.curve25519-aes-sha2) lets the server store encrypted key backups it cannot read. — [Matrix spec E2EE key backup section](https://spec.matrix.org/latest/client-server-api/#server-side-key-backups)
- Matrix has an IETF MLS (RFC 9420) profile in development to replace Olm/Megolm; rollout is staged, no firm PQ timeline public. — [ungovernable.tech Matrix KB](https://ungovernable.tech/kb/matrix) and [QNSQY Matrix PQC roadmap](https://quantumsequrity.com/blog/matrix-protocol-pqc)

### Inferences
- Matrix's federation is a deliberate metadata trade-off: resilience and self-hostability come at the cost of replicating the social graph and room metadata across every participating server, so a compromised or malicious homeserver learns the full relationship graph of its users' rooms.
- Megolm's single-ratchet-per-room design is a performance optimization for large rooms (avoiding N×N Olm sessions) but weakens group forward secrecy relative to Signal's per-message Sender Keys / MLS TreeKEM.
- Because E2EE is opt-in per room and identity portability is poor (rebinding @user:old to @user:new loses context), Matrix's real-world E2EE posture depends heavily on client (Element) defaults and admin policy, not the spec alone.

### Gaps
- Quantitative data on Megolm ratchet rotation intervals and default key backup enablement across major homeservers (Synapse, Dendrite) is not established in the sources consulted.
- Whether Matrix's MLS migration will be mandatory for existing rooms, and the timeline, is not publicly firm.

## Key Question 2: What is XMPP with OMEMO and how does it compare to Signal for federated messaging?

### Takeaway
OMEMO (XEP-0384) adapts the Signal Protocol's Double Ratchet + X3DH to federated XMPP, giving per-device sessions and multi-device sync; however, E2EE is client-dependent (not default), OMEMO remains Experimental status (v0.9.1, 2026), it provides only weak forward secrecy until both sides complete the key exchange, and the XMPP server still sees metadata (sender, recipient, timestamps, device IDs in plaintext headers).

### Cited Findings
- OMEMO is specified in XEP-0384, status Experimental, version 0.9.1 (2026-04-06), by the XMPP Standards Foundation. — [XEP-0384 official spec](https://xmpp.org/extensions/xep-0384.html)
- XMPP is federated: independently operated servers exchange messages; an account is `name@example.org`; E2EE and federation are separate properties — XMPP alone does not establish an encrypted conversation. — [ungovernable.tech XMPP/OMEMO KB](https://ungovernable.tech/kb/xmpp-omemo)
- OMEMO uses X3DH key agreement (Curve25519/Ed25519, SHA-256, "OMEMO X3DH" info string, ~100 prekeys, min 25) and the Double Ratchet (HKDF-SHA-256 root chain, HMAC-SHA-256 chain key, AES-256-CBC + HMAC-SHA-256 message encryption, 128-bit truncated auth tags). — [XEP-0384 official spec sections 4.2-4.4](https://xmpp.org/extensions/xep-0384.html)
- OMEMO maintains separate long-standing Double Ratchet sessions with each device of each contact; each message is encrypted with a fresh random key and an encrypted header per recipient device; the common encrypted payload is included once. — [XEP-0384 official spec section 1.2](https://xmpp.org/extensions/xep-0384.html)
- OMEMO provides weak forward secrecy: the session key is protected only once both parties complete the key exchange (citing Dakez et al. PoPETs 2018). — [XEP-0384 requirements section 2](https://xmpp.org/extensions/xep-0384.html)
- OMEMO's threat model explicitly states the protocol does not protect against attackers who rely on metadata and traffic analysis; key bundles and device lists are published via PEP (XEP-0060/XEP-0163) with open access model; plaintext device IDs leak metadata. — [XEP-0384 threat model section 2.1](https://xmpp.org/extensions/xep-0384.html) and [OMEMO cryptographic analysis report](https://conversations.im/omemo/audit.pdf)
- XMPP+OMEMO group chats require a non-anonymous, members-only MUC (XEP-0045); each participant fetches every member's device list and bundle before sending; the header contains one <keys> block per participant including sender's own devices. — [XEP-0384 group chats section 5.8](https://xmpp.org/extensions/xep-0384.html)
- OMEMO's pairwise Signal sessions have security properties similar to the Signal application; the XMPP server model differs but the protocol does not rely on trusting the server. — [OMEMO cryptographic analysis report](https://conversations.im/omemo/audit.pdf)
- Fragmentation: most clients remain on OMEMO v0.3.0 despite the spec reaching v0.9.0 (April 2025); OMEMO can be disabled even in clients that support it, so encryption is not guaranteed by default. — [Grokipedia OMEMO](https://grokipedia.com/page/OMEMO) and [soatok.blog against XMPP+OMEMO](https://soatok.blog/2024/08/04/against-xmppomemo)
- OMEMO provides break-in recovery (post-compromise security) after a few communication rounds under its stated assumptions. — [XEP-0384 requirements section 2](https://xmpp.org/extensions/xep-0384.html)

### Inferences
- OMEMO brings Signal-grade pairwise cryptography to a federated architecture, but its security is only as strong as the weakest client implementation and the user's decision to enable it — unlike Signal, there is no platform-level enforcement that E2EE is always on.
- Because device lists and bundles live on each user's home server via PEP, metadata (who has devices, when they publish keys) is visible to servers, and cross-server messages traverse multiple administrative domains, increasing metadata exposure versus Signal's single centralized service.
- OMEMO's weak forward secrecy (protection only after both sides complete the key exchange) is a concrete, documented gap versus Signal's stronger per-message forward secrecy.

### Gaps
- No reliable figure for the fraction of XMPP users actually on OMEMO-enabled clients vs. plaintext; mark as gap.
- Concrete performance data for OMEMO group fanout (N recipients) at scale is not provided in the sources consulted.

## Key Question 3: What is the Wire Protocol (Proteus) and its security properties?

### Takeaway
Wire's Proteus protocol is an open-source implementation of the Axolotl/Double Ratchet using Curve25519, ChaCha20/HMAC-SHA256, HKDF, with pre-keys for offline initiation; it provides forward secrecy and post-compromise security claims, but an independent ETH Zürich analysis found Wire achieves only weak forward secrecy and does not achieve PCS against strong adversaries with access to compromised users' private keys. Wire has since added IETF MLS (RFC 9420) as a newer E2E option alongside Proteus.

### Cited Findings
- Wire's cryptography is based on an open-source Proteus implementation of the Axolotl/Double Ratchet protocol; pre-keys let encrypted conversations start when both parties are offline. — [Wire Security & Privacy page](https://www.wire.com/en/security) and [Wire support FS/PCS article](https://support.wire.com/hc/en-us/articles/10959534673565-Perfect-Forward-Secrecy-and-Post-Compromise-Security)
- Proteus primitives: Curve25519 for ECDH, ChaCha20 stream cipher, HMAC-SHA256 for MACs, HKDF for key derivation; AES-GCM 256 + HKDF-SHA512 for call media. — [Wire Security & Privacy page](https://www.wire.com/en/security)
- Wire claims each message is encrypted with new keys; keys rotate during calls and after a participant leaves; old keys are deleted when no longer used; forward secrecy and post-compromise security are claimed. — [Wire Security & Privacy page](https://www.wire.com/en/security)
- Wire supports up to 8 devices per account, each with its own keys; sign-up needs username and email (no phone number); delivered messages are deleted from servers immediately. — [PrivacyPick Wire review](https://privacypick.com/messengers/wire)
- ETH Zürich master's thesis ("Breaking Cryptography in the Wild: The Loose Ends of the Wire App"): Proteus guarantees only weak forward secrecy; Wire does not achieve post-compromise security against strong adversaries with access to compromised users' private keys, nor against weaker adversaries with temporary oracle access; protocol-level and application-level vulnerabilities let a malicious server tamper with message order, redirect messages to unintended groups, compromise group confidentiality, and undermine forward secrecy. — [ETH Zürich thesis PDF](https://ethz.ch/content/dam/ethz/special-interest/infk/inst-infsec/appliedcrypto/education/theses/masters-thesis_andreas-tsouloupas.pdf)
- Wire currently supports two E2E protocols: Proteus (Double Ratchet, used by default) and MLS (IETF Messaging Layer Security, in active development). — [ETH Zürich thesis PDF](https://ethz.ch/content/dam/ethz/special-interest/infk/inst-infsec/appliedcrypto/education/theses/masters-thesis_andreas-tsouloupas.pdf)
- Wire is migrating toward MLS (IETF standard, RFC 9420) for scalable groups with forward secrecy and post-compromise security; Wire co-developed MLS and is "the only platform fully secured by MLS." — [Wire Security & Privacy page](https://www.wire.com/en/security) and [Wire MLS page](https://wire.com/en/messaging-layer-security)
- Wire is open-source (GitHub), ISO 27001/27701 certified, servers in Germany and Ireland; uses APN/FCM push services but does not share message/call data with them. — [Wire Security & Privacy page](https://www.wire.com/en/security)

### Inferences
- Proteus inherits the Double Ratchet's design but Wire's specific group/key-management implementation has demonstrated weaknesses (weak-PFS, no PCS under strong compromise), so Proteus should not be treated as equivalent to the reference Signal Protocol security without qualification.
- Wire's MLS migration is a response to the scalability and security limits of the Proteus Double Ratchet for large groups, mirroring Matrix's similar MLS migration.
- Wire's no-phone-number model and immediate message deletion are metadata-protective design choices relative to Signal, but Wire remains a centralized service (servers in DE/IE) so the operator sees metadata (registration email, username, device info, timestamps).

### Gaps
- No public, quantified statement from Wire on what fraction of conversations have migrated from Proteus to MLS as of 2026.
- The exact default (Proteus vs MLS) for 1:1 vs group conversations on current clients is not stated in the sources consulted.

## Key Question 4: What is the Session app protocol (Oxen/Loki) and how does it handle metadata minimization?

### Takeaway
Session (Oxen Privacy Tech Foundation) is a decentralized, phone-number-free messenger built on a staked Session Node network (Arbitrum L2 blockchain) with 3-hop onion routing; identity is an Ed25519 key pair (no phone/email), messages route through service nodes so no single node sees both sender and recipient, and it uses a custom Session Protocol (X25519/XSalsa20-Poly1305/Ed25519) rather than the Signal Protocol because that protocol assumes central servers and persistent pre-key storage. It explicitly does not provide perfect forward secrecy in one-on-one mode (ephemeral-static DH) and is out of scope against a global passive adversary.

### Cited Findings
- Session is an open-source, public-key-based secure messaging app by the Oxen Privacy Tech Foundation (formerly Loki Foundation); uses decentralized storage servers and an onion routing protocol for E2EE messages with minimal metadata exposure; supports multi-device syncing, offline inboxes, voice/video calling. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) section 1
- Session does not require a phone number, email, or identifier; identity is a pseudonymous Ed25519 public-private key pair generated on-device; account recovery uses a mnemonic "Recovery Password" (long-term private key). — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) section 4.3 and [Oxen FAQ](https://github.com/oxen-io/loki-docs/blob/master/docs/FAQ.md)
- The Session Node network is a staked, permissionless routing/storage network on Arbitrum (Ethereum L2); node operators stake Session Tokens (Sybil resistance via financial requirement); nodes earn rewards and can be slashed/locked for misbehavior. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) section 3.1
- Onion requests: client builds a 3-hop randomized path through Session Nodes; first node knows client IP + middle node; middle knows first + last but not client/destination; last knows middle + destination IP; payload is E2EE for the destination. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) section 3.2
- Messages are replicated across swarms of 5–10 Session Nodes (Nmin=5, Nmax=10, Ntarget=7) for redundancy; each user's Account ID maps deterministically to a swarm. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) section 4.2
- Session Protocol one-on-one: message padded to 160-byte multiple, signed with Ed25519, then encrypted with ephemeral X25519 + recipient's X25519 (derived from recipient's Ed25519) using XSalsa20-Poly1305; this is ephemeral-static DH, so it is a stateless protocol. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) section 4.7.2
- Session deliberately does NOT use the Signal Protocol because it assumes a central server, strong client-state synchronization, and persistent pre-key storage — assumptions that fail in a decentralized swarm network with message expiry. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) section 4.7
- Session explicitly states it does not provide perfect forward secrecy (section 7.1 of the paper); groups use a shared symmetric key rotated on membership change (XChaCha20-Poly1305); communities (100+ members) use server-side fanout with shared keys. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) sections 5.2, 5.4, 7
- Out of scope against: network adversary active attacks, global passive adversary (traffic analysis on first/last onion hops can deanonymize), out-of-band key discovery linking real identity to Account ID. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) section 2.3
- A 2026 ePrint analysis (Practical Attacks on Session Messenger and Oxen Blockchain) found seven vulnerabilities, including flaws in Oxen consensus allowing network takeover. — [ePrint 2026/773](https://eprint.iacr.org/2026/773)
- Session mobile uses proxy routing (single hop, weaker than desktop's 3-hop onion) because full Lokinet integration for mobile was not ready. — [Oxen FAQ](https://github.com/oxen-io/loki-docs/blob/master/docs/FAQ.md)

### Inferences
- Session's metadata minimization is architectural (no identifiers, no central server, onion routing) rather than purely cryptographic; it trades the Signal Protocol's strong forward secrecy/post-compromise guarantees for decentralization and anonymity in a low-latency network that remains vulnerable to global passive traffic analysis.
- Ephemeral-static one-on-one encryption means Session's pairwise messages lack forward secrecy: compromise of a long-term key exposes past messages. This is a documented, deliberate design choice driven by the decentralized store-and-forward model.
- The staked node model introduces a new trust assumption (financial Sybil resistance) and a new attack surface (blockchain consensus), as evidenced by the 2026 ePrint attack paper.

### Gaps
- Session's current (post-2025 Oxen/Loki rebrand and Arbitrum migration) protocol details beyond the 2020/2024 arxiv paper are not fully captured; mark version-specific crypto details as potentially outdated.
- No public, quantified node count or geographic distribution for the Session Node network in the sources consulted.

## Key Question 5: What is Briar's approach (peer-to-peer, no servers) and its trade-offs?

### Takeaway
Briar is a serverless peer-to-peer messenger: no central server, messages sync directly between devices over Tor (internet) or Bluetooth/Wi-Fi/memory cards (offline); contacts added via QR code/briar:// link; all data stored locally; E2EE by design. Trade-offs: Android-only (no iOS, desktop beta), asynchronous delivery requires both parties reachable or the optional always-on Briar Mailbox, and it trades convenience for the elimination of server-side metadata.

### Cited Findings
- Briar does not rely on a central server; messages are synchronized directly between users' devices; over the Internet it routes via Tor hidden services; without Internet it syncs via Bluetooth, Wi-Fi, or removable storage. — [briarproject.org how-it-works](https://briarproject.org/how-it-works/)
- Briar provides private messaging, public forums, and blogs; contact lists are encrypted and stored on each user's own device; every forum subscriber keeps a copy of content (no single deletion point). — [briarproject.org how-it-works](https://briarproject.org/how-it-works/)
- Briar's threat model assumes comprehensive monitoring of long-range channels, limited monitoring of short-range channels, unlimited adversary devices, and some user devices controlled by the adversary; it assumes standard cryptographic primitives cannot be broken. — [briarproject.org how-it-works](https://briarproject.org/how-it-works/)
- Briar is open source (GPLv3), free, non-profit; Briar 1.5.24 released October 30, 2026; project in maintenance mode as of July 2026; Android-only, no iOS plans, desktop companion in beta. — [briarproject.org](https://briarproject.org/) and [europeanpurpose.com Briar review](https://europeanpurpose.com/tool/briar) and [briarproject.org news maintenance mode](https://briarproject.org/news/2026-maintenance-mode/)
- Briar Mailbox is a separate always-on device that accepts messages for offline users, enabling asynchronous delivery in pure P2P mode. — [d-central.tech Briar overview](https://d-central.tech/private-messaging-for-bitcoiners)
- Because there is no store-and-forward server, peer-to-peer delivery historically required both parties to be reachable (client retries until recipient comes online); Briar Mailbox softens this. — [d-central.tech Briar overview](https://d-central.tech/private-messaging-for-bitcoiners)
- No voice/video calls; battery drain when running Tor + Bluetooth continuously; contact adding is complex (QR code required). — [xmr.club Briar review](https://xmr.club/tools/briar) and [guillaumelimare.com](https://www.guillaumelimare.com/en/alternatives/messagerie-instantanee/briar)
- Briar's differentiator: "even encrypted-content-on-a-server is metadata exposure, and the only way to truly eliminate metadata is to not have a server" — it removes operator infrastructure entirely from the trust path. — [xmr.club Briar review](https://xmr.club/tools/briar)

### Inferences
- Briar's serverless design is the strongest possible metadata minimization (no server = no server logs to subpoena or seize), but the cost is availability: messages only deliver when both endpoints (or a Mailbox) are online/reachable, making it unsuitable as a primary always-available messenger.
- Tor routing hides IP and relationship graph from network observers when online, but low-latency Tor remains vulnerable to traffic-correlation attacks (a known limitation, not unique to Briar).
- Maintenance-mode status and Android-only platform limit Briar's viability for cross-platform or iOS deployments.

### Gaps
- The specific E2EE cryptographic suite Briar uses (e.g., which ratchet, key sizes) is not stated in the sources consulted; mark as gap.
- No independent quantitative audit findings (beyond "independently audited" claim) are detailed in the sources consulted.

## Key Question 6: How do these protocols handle forward secrecy, post-compromise security, multi-device, and metadata protection?

### Takeaway
Signal Protocol (Double Ratchet + X3DH + Sender Keys/MLS) gives strong per-message forward secrecy and post-compromise security with native multi-device, but centralized metadata. Matrix (Olm/Megolm) gives 1:1 forward secrecy but weaker group forward secrecy (Megolm session ratchet) and exposes metadata via federation. OMEMO (XMPP) gives weak forward secrecy (only after both sides complete key exchange) with break-in recovery, client-dependent multi-device, and server-visible metadata. Wire Proteus claims FS/PCS but an independent analysis found only weak-PFS and no PCS under strong compromise; Wire is migrating to MLS. Session explicitly lacks pairwise forward secrecy (ephemeral-static DH) but minimizes metadata via onion routing and no identifiers. Briar provides E2EE with no forward-secrecy ratchet details published and minimizes metadata by having no server at all.

### Cited Findings
- Signal Protocol: Double Ratchet combines DH ratchet + symmetric KDF ratchet for new ephemeral keys per message, ensuring forward secrecy and post-compromise security; X3DH for session setup; Sender Keys for groups; MLS (RFC 9420) now standardized for large groups. — [Signal Protocol specifications](https://signal.org/docs/specifications/) (referenced by OMEMO XEP-0384 spec sections 4.2-4.3) and [LockdownGuide comparison](https://lockdownguide.slidesmaster.com/blog/secure-messaging-protocols-signal-vs-wire-vs-matrix)
- Matrix Olm: 1:1 forward secrecy (fresh keys per message); Megolm groups: session-based ratchet, compromise of current ratchet exposes future messages until rotation (weaker group FS). — [Wire blog on Matrix](https://wire.com/en/blog/matrix-not-safe-eu-data-privacy) and [ePrint 2023/1300](https://eprint.iacr.org/2023/1300.pdf)
- OMEMO: weak forward secrecy (session key protected only once both parties complete key exchange); break-in recovery after a few rounds; multi-device via per-device Double Ratchet sessions + PEP device lists/bundles. — [XEP-0384 spec sections 2, 4](https://xmpp.org/extensions/xep-0384.html)
- Wire Proteus: claims FS and PCS; ETH Zürich analysis found only weak-PFS and no PCS against strong adversaries with compromised private keys or temporary oracle access. — [ETH Zürich thesis](https://ethz.ch/content/dam/ethz/special-interest/infk/inst-infsec/appliedcrypto/education/theses/masters-thesis_andreas-tsouloupas.pdf)
- Session: explicitly does not provide perfect forward secrecy (ephemeral-static pairwise encryption); groups rotate shared symmetric key on membership change (partial PCS via key rotation); multi-device via configuration messages/namespaces/syncing communities. — [Session arxiv paper 2002.04609](https://arxiv.org/html/2002.04609v3) sections 5.4, 6.1, 7
- Briar: E2EE all communication between devices; specific forward-secrecy/PCS ratchet properties not detailed in sources consulted (gap). — [briarproject.org how-it-works](https://briarproject.org/how-it-works/)
- Metadata: Matrix servers see sender/recipient/device/timestamp/IP + room state via federation; XMPP servers see metadata and OMEMO leaks plaintext device IDs; Wire (centralized, DE/IE) sees registration email/username/device info/timestamps but deletes delivered messages; Session hides IP via 3-hop onion and uses no identifiers (but vulnerable to global passive traffic analysis); Briar has no server, so no server-held metadata, using Tor for online and local transports for offline. — [Wire blog on Matrix metadata](https://wire.com/en/blog/matrix-not-safe-eu-data-privacy), [XEP-0384 threat model](https://xmpp.org/extensions/xep-0384.html), [Wire Security & Privacy](https://www.wire.com/en/security), [Session arxiv paper](https://arxiv.org/html/2002.04609v3), [briarproject.org how-it-works](https://briarproject.org/how-it-works/)

### Inferences
- Forward secrecy and post-compromise security are strongest in per-message ratchet designs (Signal, Wire Proteus claim) and weakest in session/shared-key designs (Megolm, Session pairwise, OMEMO weak-FS); there is a consistent trade-off between these cryptographic guarantees and decentralized/store-and-forward scalability.
- Metadata protection is orthogonal to message encryption: Signal encrypts content but centralizes metadata; Matrix/OMEMO federate metadata across servers; Session and Briar attack metadata at the network/architecture layer (onion routing, no server).
- No protocol in the comparison simultaneously achieves strong per-message FS/PCS, full multi-device, and strong metadata protection; each makes a different compromise.

### Gaps
- Briar's specific forward-secrecy/post-compromise-security cryptographic properties are not documented in the sources consulted.
- No head-to-head, peer-reviewed quantitative comparison of metadata leakage volume across these protocols exists in the sources consulted.

## Key Question 7: What are the licensing implications of each protocol's reference implementation?

### Takeaway
Licensing varies widely and is not uniform across "protocol" vs "reference implementation": XMPP/OMEMO and the Signal Protocol specifications are public-domain/royalty-free, while reference client/server implementations carry copyleft (GPLv3/AGPLv3) or permissive (Apache 2.0) licenses; this matters for Pinpoint because adopting a reference library (not just the spec) inherits its license obligations.

### Cited Findings
- X3DH and Double Ratchet specifications (Signal) are placed in the public domain; OMEMO (XEP-0384) is XMPP Standards Foundation copyright 2015–2026, standards-track Experimental; OMEMO client implementations (e.g., Conversations) are typically GPLv3. — [XEP-0384 spec legal/copyright](https://xmpp.org/extensions/xep-0384.html) and references to public-domain X3DH/Double Ratchet within it
- Olm (Matrix) reference crypto library is open source; Element client is AGPLv3; Synapse server is Apache 2.0; Matrix.org Foundation governs the spec. — [Matrix.org Foundation / spec governance](https://spec.matrix.org/latest/) and [ungovernable.tech Matrix KB](https://ungovernable.tech/kb/matrix) (licensing noted as implementation-dependent)
- Wire: source code is "100% open source" on GitHub (wireapp); clients typically GPLv3; Wire claims full transparency. — [Wire Security & Privacy page](https://www.wire.com/en/security) and [GitHub wireapp](https://github.com/wireapp/wire)
- Session: open-source; the arxiv paper is CC BY 4.0; Session client/source licensing (e.g., GPLv3) is not stated in the sources consulted (gap). — [arxiv 2002.04609 license](https://arxiv.org/html/2002.04609v3) and [Oxen/Session docs](https://docs.oxen.io/oxen-docs/products-built-on-oxen/session)
- Briar: GPLv3, free, non-profit. — [europeanpurpose.com Briar review](https://europeanpurpose.com/tool/briar) and [briarproject.org](https://briarproject.org/)

### Inferences
- "Open protocol" does not mean "permissive reference implementation": a project adopting OMEMO, Olm, or Proteus reference code must check the specific library license (GPLv3 copyleft vs Apache 2.0 permissive) because it directly affects whether Pinpoint can remain proprietary or must open-source derivative works.
- Public-domain cryptographic specifications (X3DH, Double Ratchet) are safest for clean-room reimplementation without license inheritance; reference libraries (libsignal, olm, proteus) carry their own licenses that must be audited before linking.
- Briar's GPLv3 and Element's AGPLv3 are strong copyleft that would obligate derivative works to remain open-source; Synapse's Apache 2.0 and the public-domain Signal specs are more permissive.

### Gaps
- Exact license of Session's reference client library is not confirmed in sources consulted (mark as gap).
- Exact license of Wire's Proteus reference implementation (GPLv3 vs other) is not explicitly stated in sources consulted (mark as gap).
- No analysis of license compatibility with Pinpoint's existing Rust dependency tree is included; that requires a separate license audit.

## Notes on Pinpoint's ECIES approach (context for comparison)
Pinpoint's documented wire contract uses ECIES (session cookie + X-CSRF-Token double-submit, plain HTTP only for loopback) in src/api.rs; per AGENTS.md, the password/session/token wire contract lives in src/api.rs + tests/ and changes require a contract test update and possibly an ADR. ECIES is an elliptic-curve integrated encryption scheme (hybrid: ECDH key agreement + symmetric encryption + MAC) that is generally one-way/stateless per message, providing confidentiality and integrity but not the Double Ratchet's forward secrecy/post-compromise security unless combined with ratcheting. None of the sources consulted detail Pinpoint's exact ECIES parameterization; that is internal to the repo and should be cross-checked against src/api.rs and tests/contract.rs before drawing conclusions.
