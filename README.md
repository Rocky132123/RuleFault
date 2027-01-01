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

## Phase 5C · Local inference

The [64-scenario evaluation](docs/phases/PHASE-05C-LOCAL.md) used a cached Qwen3 4B Instruct model on CPU. Review the saved predictions without installing Ollama by running these commands from the repository root.

    cargo run --offline --locked --manifest-path probe/Cargo.toml --example score -- probe/evaluation/qwen3-cpu.jsonl
    cargo run --offline --locked --manifest-path probe/Cargo.toml --example simulate -- --replay
    cargo run --offline --locked --manifest-path probe/Cargo.toml --example score -- probe/target/replay.jsonl

For interactive synthetic text only, use `cargo run --offline --locked --manifest-path probe/Cargo.toml --example simulate -- --local` with Ollama already running locally and `qwen3:4b-instruct` installed. The adapter never pulls a model. “No” keeps a rejected report for correction. “Cancel” clears it.

The [reviewed replay](docs/phases/PHASE-05C-LOCAL.md#review--2026-12-30) matched 181/192 final fields and 57/64 response categories. It retained 0 unsupported amounts among 155 draft numbers on this set. Timings come from the original run. New wording still needs independent testing.

All 92 local tests passed on Windows with Rust 1.101.0. Real inference produced errors. Live calls and authentication remain unverified.

## Phase 5D.1 · Review the independent holdout

The 43 scripted cases and 64 previously evaluated Qwen turns are regression data. The new [review guide](docs/phases/PHASE-05D-INDEPENDENT-EVALUATION.md#3-manual-review) covers 100 synthetic scenarios, including 43 multi-turn conversations. All 100 proposals are provisional at delivery. No human decisions, frozen snapshot or holdout predictions exist yet.

From the repository root on this Windows workspace, start with

    .\review.cmd status
    .\review.cmd pending
    .\review.cmd show A01

For blind review, write your answers before opening the proposal. For assisted review, run `.\review.cmd proposed A01`. Read the guide before recording any decision. Progress is local and ignored by Git. Back up `probe/evaluation/holdout/reviews/` privately. The review tool never calls Ollama. Use `.\review.cmd demo` for a hand-scored development fixture. All 109 Windows tests passed. Fresh installations need cached dependencies including sha2 and serde_derive for offline use.

### Protect review decisions

A saved decision cannot be replaced by accident. `revise` shows the current one and asks for its fingerprint and a reason. Earlier decisions stay in local history.

    .\review.cmd progress
    .\review.cmd validate
    .\review.cmd revise A01
    .\review.cmd backup D:\private\review-copy
    .\review.cmd verify-backup D:\private\review-copy

Run `.\review.cmd help` for all commands and `.\review.cmd safety-demo` for a walkthrough on temporary synthetic data. The [Phase 5D.1B record](docs/phases/PHASE-05D1B-REVIEW-SAFETY.md) explains recovery and limits. All 137 Windows tests passed after this change.

## Phase 5E · Simulate a voice call in text

    .\voice-demo.cmd
    .\voice-demo.cmd --script

Type what the caller says and interrupt, stay silent or delay an answer with the commands in `/help`. `--script` plays four complete calls. `--debug` shows the session state. On other systems run `cargo run --offline --locked --manifest-path probe/Cargo.toml --example voice`. No audio, telephone, account or model is used by default, and every owner is simulated. The [Phase 5E record](docs/phases/PHASE-05E-VOICE-ORCHESTRATION.md) has diagrams, limits and troubleshooting. All 166 Windows tests passed after this change.
