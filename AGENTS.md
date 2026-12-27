# Codex engineering guide

Read `README.md`, `docs/DEVELOPMENT-PLAN.md` and `docs/CURRENT-STATUS.md` before editing.

- Rust-first. Keep the domain core independent from Twilio and LLM SDKs.
- Do not say Z3, PostgreSQL, Twilio, phone calls or authentication work until implemented and tested.
- Never treat a caller-provided role as verified identity.
- All proposed requirement changes need a trusted, authenticated owner and explicit approval.
- Never auto-relax safety constraints or invent machine capabilities.
- Log event metadata with minimal personal data; do not log raw phone numbers, secrets or private call audio.
- Every implementation PR must update `docs/CURRENT-STATUS.md`, relevant phase log and `CHANGELOG.md` with tested and untested outcomes.
- Use `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Record failures exactly.
- Prioritize the single factory case and a real Conversation Relay call over speculative multi-agent complexity.

## Immediate Codex task

Run the baseline tests, audit the current code and implement a carefully scoped next step on `feature/constraint-schema` (not directly on main). Start with stable constraint identifiers, ownership fields and immutable versions with tests. Do not add voice until the state transitions and provenance are reviewed.
