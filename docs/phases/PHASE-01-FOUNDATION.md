# Phase 01 — Foundation

## Objective
Produce a reproducible Rust baseline with clear state transitions, tests, repository structure, and truthful documentation.

## Baseline source summary
`src/lib.rs` implements `Job::check()` using positive integer units, integer production rate, and hours. It computes capacity = rate * hours in u64, shortfall = max(0, required - capacity), minimum_hours = ceil(required/rate). `Case` allows a feasible revised hours proposal from a blocked state and a decision from a simulated supervisor role.

`src/main.rs` offers local demonstration values. `tests/factory.rs` contains eight test functions for shortage, rounding, exact capacity, overflow robustness, infeasible proposal, unauthorized self-approval, decline/retry, and disallowed state transition.

## Issues discovered
1. `Role::Supervisor` is a caller-provided enum, not authenticated identity.
2. A feasible capacity check does not verify staffing, qualification, machine maintenance windows, safety or deadlines.
3. Proposals are not persistent or versioned; concurrency is not addressed.
4. Z3 is not integrated yet; this is direct arithmetic.
5. The initial Windows environment lacked Cargo. A workspace-local Rust installation enabled verification.
6. The project must be deployed and callable by judges; a CLI is not enough.

## Engineering decisions
- Keep simple arithmetic model as a stable test fixture.
- Implement identity and authorization before enabling real approval endpoints.
- Add explicit status, durable event history and case IDs in next module.
- No worker monitoring or performance scoring.

## Test results
On 2026-12-27, the first PowerShell run reported `The term 'cargo' is not recognized as the name of a cmdlet, function, script file, or operable program.`

After installing Rust 1.101.0 on Windows (x86_64-pc-windows-gnu), `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` both exited with code 0. `cargo test` passed all eight integration tests with zero failures.

For 100 units at 20 per hour, the CLI rejected four hours with a 20-unit shortfall. Five hours reached Pending, denied worker approval and accepted simulated supervisor approval. A zero rate produced `Expected four positive integers: units rate original_hours revised_hours` and exited with code 2 as expected.

## Next module
Typed constraint schema, ownership and immutable version history.
