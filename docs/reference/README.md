# Reference

*Information-oriented*: precise, factual specifications consulted during implementation. No opinions or tutorials — only accurate technical facts.

## Core Documents

| Document | Contents |
|---|---|
| [Actors and Accounts](./actors-and-accounts.md) | Roles, identity/visibility fields, account model |
| [Profile and Visibility Model](./profile-and-visibility-model.md) | Default-empty non-friend profile rule, relationship-based views |
| [Domain Data Model](./domain-data-model.md) | Core entities (User, LocationShare, MovementTrail, Cache, Challenge, etc.) |
| [API Contract](./api-contract.md) | Versioned `api/v1` HTTPS + WebSocket endpoints summary |
| [API Contract Reference (archived)](../archive/api-contract-reference.md) | Target design from the Go and FastAPI era; not built |
| [API Security Implementation (archived)](../archive/api-security-implementation.md) | Target design from the Go and FastAPI era; the implemented controls are in the API contract |
| [Technology Stack and Infrastructure](./technology-stack-and-infrastructure.md) | The Rust stack, its PostgreSQL store, and the alternatives it rejected (Flutter, FastAPI) |
| [Security Control Register](./security-control-register.md) | SC-01 through SC-09: problem/relevance/implementation/test/limitation |
| [MVP Requirements and Acceptance Criteria](./mvp-requirements-and-acceptance-criteria.md) | REQ-01 through REQ-09 with acceptance criteria and explicit non-goals |
| [Requirements Traceability Matrix](./requirements-traceability-matrix.md) | REQ → UI → API → DB → security control → test → evidence |
| [UI Navigation and Wireframes](./ui-navigation-and-wireframes.md) | Primary navigation and key screens |

## About This Layer

Reference material mirrors the system structure and stays strictly descriptive. See the [Diátaxis reference guide](https://diataxis.fr/reference/) for writing principles.

**Looking for:**
- Architecture rationale? → [wiki Architecture index](https://github.com/Prince-of-Nothing/Pinpoint/wiki/Architecture-Index)
- Deferred-feature discussion? → [wiki Explanation index](https://github.com/Prince-of-Nothing/Pinpoint/wiki/Explanation-Index)
- How-to guides? → [wiki How-To index](https://github.com/Prince-of-Nothing/Pinpoint/wiki/How-To-Index)
- Tutorials? → [wiki Tutorials index](https://github.com/Prince-of-Nothing/Pinpoint/wiki/Tutorials-Index)
