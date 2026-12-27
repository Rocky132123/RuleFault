# Changes
## Unreleased · Offline relay simulation · 2026-12-27
- Added a local read-back and confirmation exercise, disconnected-session tests and an offline Windows runner. Live-facing code remains limited to the fixed probe.
- Passed 37 domain and 12 relay tests, formatting, Clippy and both examples locally. Live speech and provider latency remain unverified.

## Unreleased · ConversationRelay probe · 2026-12-27
- Added a standalone one-turn Rust WebSocket probe and a test TwiML template. Three synthetic tests and all 24 original domain tests passed locally. A live Twilio call and speech latency remain unverified.

## Unreleased · Phase 3 · 2026-12-27
- Added clock polling, protected against backdated approvals and blocked resolution while demand or rate corrections await confirmation. All 37 offline domain tests and the executable simulation passed.
- Added simulated resolution decisions, immutable proposal references, replay receipts and a bounded reminder history.
- Verified 33 tests, formatting, Clippy and the three-path executable demo on Windows. Authentication, scheduling, durable replay protection and operational authorization remain outside this simulation.

## Unreleased · Phase 2 · 2026-12-27
- Added a Rust library module for typed factory constraints, stable IDs, reported sources, simulated decision rights and immutable revision histories.
- Added confirmed-input capacity checks with versioned conflict details. Rejected stale, repeated and unauthorized decisions.
- Verified formatting, Clippy and 24 passing tests on Windows, including all eight original tests. The CLI remains unchanged. Authentication, persistence and live integrations remain unimplemented.

## 0.1.0 · 2026-12-26
- Added the local capacity check, role-based approval simulation and eight integration tests.
- Documented the build plan, Windows commands, design decisions, limitations and presentation example in README.md and docs/01-engine.md.


## 0.1.1 — 2026-12-27 (documentation/CI package)
- Audited baseline source; documented unverified assertions and missing infrastructure.
- Added Codex instructions, development plan, phase log, current status, MIT license and GitHub Actions CI.
- No changes to application runtime behavior.
- Verified formatting, Clippy and all eight integration tests on Windows with Rust 1.101.0. Checked the CLI with infeasible, feasible and invalid inputs. Live calls and authentication remain unimplemented.
