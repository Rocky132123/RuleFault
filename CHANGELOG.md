# Changes
## Unreleased · Offline model gateway · 2026-12-27
- Added a synthetic transcript study for provider-independent factory report interpretation.
- Added a Rust provider interface, a scripted adapter, strict candidate validation and one-use response tracking. Both demo paths use the same read-back and simulated owner checks.
- Passed 72 tests including nine new gateway tests, formatting, Clippy and both examples. All 43 scripted scenarios matched expected results. Real inference and live calls remain untested.

## Unreleased · Feature branch delivery · 2026-12-27
- Added standing instructions for tests, parallel documentation, scoped staging, Conventional Commits, normal pushes and PR verification. Development reports now include GitHub links and the full commit hash.

## Unreleased · Targeted clarification · 2026-12-27
- Track missing or uncertain factory fields separately so the caller can repair one value and review the complete report.
- Preserve answers through interruptions and invalidate earlier numbered read-backs after edits. Accept explicit missing clauses without guessing units. Separate owner checks still apply.
- Passed 63 offline tests, formatting, Clippy and both examples on Windows. No live calls or model requests.

## Unreleased · Documentation policy · 2026-12-27
- Added the mandatory ten-topic policy to AGENTS.md and the phase template. Each milestone now requires concurrent updates to the phase record, changelog and current status. Phase completion requires implementation, testing and documentation.
- Expanded the Phase 5 record with design alternatives, programming concepts, measured test durations and judging evidence. Earlier phase records remain intact. No runtime changes in this documentation update.

## Unreleased · Phase 5 offline intake · 2026-12-27
- Added typed order, rate and hours read-back to the synthetic demo. A matching repeat creates three unconfirmed inputs. Scripted owners review each one separately.
- Passed 54 tests, formatting, Clippy and both examples on Windows. Five new tests cover corrections, mismatches, invalid reports, interruptions and authority boundaries. No model or live provider was tested.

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
