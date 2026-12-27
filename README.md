# RuleFault × CommonGround
Twilio Voice AI Hackathon · Track 1 · 26 December 2026

One call should let a worker report a production blocker, hear why the current plan fails and request a decision from the responsible person. The first executable is a local simulation. No account or API key required.

## Plan and milestones (IST)
- Dec 26 · Define a reproducible conflict and test the decision engine.
- Dec 27–30 · Exercise the ConversationRelay workflow offline. The credit request was submitted. Live testing awaits approval after January 4, 2027 and confirmation of test number access.
- Dec 31–Jan 5 · Extract typed fields from speech, read back uncertain values, get confirmation. Test missing and misheard numbers. Keep model output separate from trusted identity and approval.
- Jan 6–12 · Link an authenticated supervisor to one pending case. Store revisions and decisions, reject stale or repeated approvals, test refusal. Add a simple timeline.
- Jan 13–19 · Run full calls including failure cases. Record latency and credit consumption. Freeze features.
- Jan 20–23 · Test from a clean checkout, verify open-source license visibility, judge access and English submission materials. Record a public YouTube demo under three minutes. Target Jan 23 submission.
- Official cutoff Jan 26 at 06:30 IST. See https://twilio.devpost.com/rules

## Windows quick start
For the complete offline check in this workspace, run `.\check-offline.cmd --workspace-tools` from the folder containing Cargo.toml. For a standard Windows installation with cached dependencies and build tools on PATH, run `.\check-offline.cmd`.

Run `cargo run --offline --locked --manifest-path probe/Cargo.toml --example simulate` to follow a [three-field factory report](docs/phases/PHASE-05-INTAKE.md) through read-back, simulated input checks and [owner review](docs/phases/PHASE-04-OFFLINE.md). No Twilio account or live connection is used.

Install stable Rust with Cargo from https://rustup.rs if needed. Extract the archive and open the folder containing Cargo.toml in VS Code. In PowerShell run:

    cargo test --offline
    cargo run --offline
    cargo run --offline -- 100 20 3 4
    cargo run --offline -- 100 20 3 5

Arguments are required units, units per hour, original hours and revised hours. All are positive whole numbers. Compare the final two runs. Roles are simulated locally. Never expose this binary as an approval endpoint.

## Development record
Run `cargo run --locked --example resolution` for the [CommonGround resolution demo](docs/phases/PHASE-03-RESOLUTION.md). It simulates owner decisions, duplicate deliveries and two unanswered reminders. A feasible plan does not authorize operations.

The [Phase 2 walkthrough](docs/phases/PHASE-02-CONSTRAINT-SCHEMA.md) explains how the library records proposed and confirmed inputs, checks simulated decision rights and reports conflicts. Run `cargo test --test constraints` to exercise this API. The CLI still demonstrates the original foundation workflow.

Read docs/01-engine.md alongside src/lib.rs. For each feature or fix, update the phase note and CHANGELOG.md in the same change. Use docs/template.md. Keep untested claims separate from observed results.


## Verified status and Codex workflow
Read [`docs/CURRENT-STATUS.md`](docs/CURRENT-STATUS.md) before interpreting the baseline as a working voice agent.
Follow [`docs/DEVELOPMENT-PLAN.md`](docs/DEVELOPMENT-PLAN.md) and [`AGENTS.md`](AGENTS.md).

The simulation asks for one unclear field at a time. Try the [numbered read-back walkthrough](docs/phases/PHASE-05-INTAKE.md#targeted-clarification--2026-12-27) to see a rate correction.

The example runs twice, first with fixed grammar and then with a [scripted provider](docs/phases/PHASE-05-GATEWAY.md). The second path asks whether “around three hours” is an estimate. Both paths require caller confirmation and separate simulated owners. No model account or paid API is used.

Run the 43-scenario evaluation from the repository root with cached dependencies.

    cargo test --offline --locked --manifest-path probe/Cargo.toml --test simulation transcript_evaluation -- --nocapture

On Windows with Rust 1.101.0, all 37 domain tests and 35 relay tests passed. See the [latest verification](docs/phases/PHASE-05-GATEWAY.md#verification). Real-model accuracy, live calls and authentication remain unverified.
