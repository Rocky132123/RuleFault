# Current status (2026-12-27)

## Available in this package
- Rust 2021 `rulefault` crate with a pure production-capacity calculator.
- State machine: Feasible, Blocked, Pending(revised hours), Approved(revised hours).
- Supervisor-only simulated decision by enum role; **not authenticated**, do not expose as an API.
- All eight integration tests passed on Windows with Rust 1.101.0. Formatting and Clippy also passed.
- Local CLI simulation.
- GitHub Actions CI configuration and project documentation included.

## NOT VERIFIED / NOT IMPLEMENTED
- No Z3 solver, Twilio voice connection, outbound call, LLM, database or dashboard.
- No real identity authentication, no secure phone number handling, no actual human approval.

## Next action
On `feature/constraint-schema`, add stable constraint identifiers, ownership fields and immutable versions with tests. Review provenance and state transitions before adding voice.
