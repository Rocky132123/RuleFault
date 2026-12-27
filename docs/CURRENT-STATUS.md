# Current status (2026-12-27)

## Available in this package
- The [offline relay exercise](phases/PHASE-04-OFFLINE.md) and isolated [probe](phases/PHASE-04-RELAY-PROBE.md) passed 12 tests. The simulation can request owner review. The live-facing probe only returns a fixed test reply.
- Rust 2021 `rulefault` crate with a pure production-capacity calculator.
- State machine: Feasible, Blocked, Pending(revised hours), Approved(revised hours).
- Supervisor-only simulated decision by enum role; **not authenticated**, do not expose as an API.
- The [Phase 2 library](phases/PHASE-02-CONSTRAINT-SCHEMA.md) tracks three typed inputs per case, their owners, reporters, sources, sequential revisions and explicit simulated decisions. Assessment uses confirmed values and identifies conflicting revisions.
- [Phase 3](phases/PHASE-03-RESOLUTION.md) binds decisions to reviewed hours, records retries once and ends unanswered proposals after two reminders. Approval, rejection and timeout paths passed the executable simulation.
- [All 49 local tests passed](phases/OFFLINE-RESULTS-2026-12-27.md) on Windows with Rust 1.101.0. The 37 domain tests include 3 unit, 13 schema, 13 resolution and 8 unchanged foundation tests. Formatting, Clippy and both demos passed offline.
- Local CLI simulation.
- GitHub Actions CI configuration and project documentation included.

## NOT VERIFIED / NOT IMPLEMENTED
- No Z3 solver, Twilio voice connection, outbound call, LLM, database or dashboard.
- No real identity authentication, no secure phone number handling, no actual human approval.
- IDs are supplied by the caller. Histories are in memory only. The CLI still uses the foundation simulation.

## Next action
Continue offline testing while credits are pending. A future live trial must independently verify the signed handshake, audible reply and speech timing. No live call or latency sample has been verified.
