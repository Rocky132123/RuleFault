# Current status (2027-01-01)

## Documentation and completion
Each milestone now follows [automatic feature branch delivery](../AGENTS.md#automatic-feature-branch-delivery). Verify the tested commit on the open PR and report the GitHub links. Merging into main and force pushing require separate approval.

Follow the [mandatory policy](../AGENTS.md) and [phase template](template.md) throughout each change. Keep the phase log, changelog and this file current together. Phase 5 remains open for reliability work. Phase 4 still needs live testing.

Phase 5C passed its local acceptance checks. The [review](phases/PHASE-05C-LOCAL.md#review--2026-12-30) separates saved CPU measurements from deterministic replay.

## Available in this package
- [Phase 5E](phases/PHASE-05E-VOICE-ORCHESTRATION.md) simulates whole voice calls in text, including interruptions, late answers, silence and separate sessions. All 166 local tests passed, including 29 new ones. Nothing was heard, spoken or dialed. Owners are simulated.
- [Phase 5D.1B](phases/PHASE-05D1B-REVIEW-SAFETY.md) protects human review decisions from accidental replacement and adds history, recovery and verified private backups. All 137 local tests passed, including 28 new ones. Human decisions remain 0, pending 100, unfrozen. No holdout inference took place.
- [Phase 5D.1](phases/PHASE-05D-INDEPENDENT-EVALUATION.md) passed 109 local tests including 17 new review and metric tests. The 100 new cases include 43 multi-turn conversations. All labels are provisional. Human decisions 0, pending 100, unfrozen. No holdout inference or scoring took place.
- [Phase 5C](phases/PHASE-05C-LOCAL.md) evaluated 64 synthetic turns on Qwen3 4B Instruct via local Ollama. The CPU run matched 60/68 supplied fields, with p50 2,138 ms and p95 2,414 ms. Reviewed replay matched 181/192 final field states, 24/27 questions and 57/64 responses. There were 0/155 unsupported draft amounts on this set. More independent testing is needed.
- The [offline model gateway](phases/PHASE-05-GATEWAY.md) validates typed suggestions, asks about estimates and conflicts, and discards duplicate or stale responses. All 43 scripted scenarios passed.
- [Targeted clarification](phases/PHASE-05-INTAKE.md#targeted-clarification--2026-12-27) asks for one unresolved value, retains known answers through interruption and rejects stale confirmations within one intake.
- [Phase 5 offline intake](phases/PHASE-05-INTAKE.md) parses a complete synthetic factory report and requires a matching read-back before opening an unconfirmed case. Separate simulated owners confirm each input before assessment.
- The [offline relay exercise](phases/PHASE-04-OFFLINE.md) can request owner review. The isolated [probe](phases/PHASE-04-RELAY-PROBE.md) only returns a fixed test reply.
- Rust 2021 `rulefault` crate with a pure production-capacity calculator.
- State machine: Feasible, Blocked, Pending(revised hours), Approved(revised hours).
- Supervisor-only simulated decision by enum role; **not authenticated**, do not expose as an API.
- The [Phase 2 library](phases/PHASE-02-CONSTRAINT-SCHEMA.md) tracks three typed inputs per case, their owners, reporters, sources, sequential revisions and explicit simulated decisions. Assessment uses confirmed values and identifies conflicting revisions.
- [Phase 3](phases/PHASE-03-RESOLUTION.md) binds decisions to reviewed hours, records retries once and ends unanswered proposals after two reminders. Approval, rejection and timeout paths passed the executable simulation.
- [All 92 local tests passed](phases/PHASE-05C-LOCAL.md#verification-and-errors) on Windows with Rust 1.101.0. The suite includes 37 domain, 4 probe, 40 simulation and 11 example tests. Formatting, Clippy, demonstrations and replay passed.
- Local CLI simulation.
- GitHub Actions CI configuration and project documentation included.

## NOT VERIFIED / NOT IMPLEMENTED
- No Z3 solver, verified Twilio voice connection, outbound call, database or dashboard. Local inference is limited to synthetic text.
- No real identity authentication, no secure phone number handling, no actual human approval.
- IDs are supplied by the caller. Histories are in memory only. The CLI still uses the foundation simulation.

## Next action
Try the text simulation with `.\voice-demo.cmd`. Its live gaps are listed in the [Phase 5E record](phases/PHASE-05E-VOICE-ORCHESTRATION.md#9-limits-and-what-live-calls-still-need).

Follow the [human review guide](phases/PHASE-05D-INDEPENDENT-EVALUATION.md#3-manual-review). Start with `.\review.cmd progress` and back up with `.\review.cmd backup <folder>`. Freeze only after manual decisions. The 43 and 64 earlier datasets now serve as regression checks.

The Twilio credit request has been submitted. Live testing awaits approval after January 4, 2027. Once funded and authorized, check number access and follow the [one-turn checklist](phases/PHASE-04-RELAY-PROBE.md). The Phase 4 live gate remains open. No provider handshake, audible reply, interruption behavior or live latency sample has been verified.
