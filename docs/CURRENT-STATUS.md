# Current status (2026-12-27)

## Available in this package
- The isolated [ConversationRelay probe](phases/PHASE-04-RELAY-PROBE.md) passed three synthetic tests including a local WebSocket exchange. No live Twilio call or speech latency measurement has been verified. Do not expand voice functionality until this live gate passes.
- Rust 2021 `rulefault` crate with a pure production-capacity calculator.
- State machine: Feasible, Blocked, Pending(revised hours), Approved(revised hours).
- Supervisor-only simulated decision by enum role; **not authenticated**, do not expose as an API.
- The [Phase 2 library](phases/PHASE-02-CONSTRAINT-SCHEMA.md) tracks three typed inputs per case, their owners, reporters, sources, sequential revisions and explicit simulated decisions. Assessment uses confirmed values and identifies conflicting revisions.
- [Phase 3](phases/PHASE-03-RESOLUTION.md) binds decisions to reviewed hours, records retries once and ends unanswered proposals after two reminders. Approval, rejection and timeout paths passed the executable simulation.
- On Windows with Rust 1.101.0, all 37 tests passed (3 unit, 13 schema, 13 resolution and 8 unchanged foundation tests). Formatting, Clippy and the three-path demo also passed offline.
- Local CLI simulation.
- GitHub Actions CI configuration and project documentation included.

## NOT VERIFIED / NOT IMPLEMENTED
- No Z3 solver, Twilio voice connection, outbound call, LLM, database or dashboard.
- No real identity authentication, no secure phone number handling, no actual human approval.
- IDs are supplied by the caller. Histories are in memory only. The CLI still uses the foundation simulation.

## Next action
Exercise the relay with synthetic events locally. A live call and speech timing still require a separate trial.
