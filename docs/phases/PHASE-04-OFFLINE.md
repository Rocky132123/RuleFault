# Phase 4 · Offline voice integration · 2026-12-27

## What this exercise proves

Can a worker ask for more time, correct a misheard number and submit one proposal without gaining decision rights? The answer is yes in the synthetic fixture. No phone, speech recognition, public endpoint or paid service participated.

The project owner reported creating the Twilio account and requesting $25 in hackathon credits. Distribution is paused until after January 4. Availability, balance and number access have not been checked. The checks here need none of them.

## Run locally

From the project root on this Windows workspace run `.\check-offline.cmd --workspace-tools`. That option selects the previously installed local Rust tools and the ignored MinGW utilities in the sibling relay worktree. With Rust, Cargo and any required native tools already on PATH, use `.\check-offline.cmd`. Both commands require cached dependencies and stop on the first failure.

To run just the synthetic example on any configured Rust system, use `cargo run --offline --locked --manifest-path probe/Cargo.toml --example simulate`. The example has no listener and prints only its built-in script.

## Follow one request

1. [The fixture](../../probe/simulation/mod.rs) supplies a simulated confirmed order of 100 units, rate of 20 per hour and three available hours. It sets the reporter and owners before processing events. Caller metadata cannot choose these IDs.
2. A setup event starts a session. Only final, nonempty prompts can make a request. The word “status” reports a shortage of 40. Four hours still falls short. “Request five hours” prompts a read-back. No revision has been created yet.
3. “Confirm 5 hours” must match the read-back and the same case review. It records a time revision and submits it for owner review. An interruption, cancellation or disconnect clears the draft. An input change forces another review. A pending rate or order correction blocks submission.
4. “Approve” returns the pending status. The only way the [example](../../probe/examples/simulate.rs) confirms hours is a separate simulated owner command. Replaying that command leaves two events total, submission and approval. Arithmetic feasibility conveys no permission to operate.
5. The [integration tests](../../probe/tests/simulation.rs) also simulate refusal and unanswered reminders. An application clock drives expiry independently of spoken commands. The clock is synthetic, with ten-second windows for demonstration.

## Design and tradeoffs

- The production-style probe still returns a fixed test reply. The domain crate is a Cargo development dependency of the probe. Only tests and examples link the simulation. The domain itself has no Twilio dependency. Shared [wire helpers](../../probe/src/lib.rs) check final prompts and build JSON text responses.
- A Rust `Session` holds an optional draft. `Option::take` removes it before processing another final utterance. A correction can replace it, but an unrelated answer cannot leave an old confirmation ready to use.
- A narrow grammar accepts positive whole-number digits or English words one through twelve. It rejects fractions, ambiguous commands and other units. The script uses one case and one proposal per exercise. There is no general language understanding or caller identification.
- A loopback test exchanges frames on three real local WebSocket connections using simulated messages. Each connection starts with a fresh session. The test keeps the same in-memory case, so a dropped draft cannot be confirmed after reconnecting, while a committed proposal survives a retry. No production session routing or restart recovery is implied.
- The separate signed probe test covers missing and invalid signatures and a fixed response. An interrupted timing trial is discarded. The simulator never opens an externally reachable decision endpoint.

## Evidence and live boundary

[Recorded results](OFFLINE-RESULTS-2026-12-27.md) include 37 domain tests, 4 probe tests, 8 simulation tests and two executable examples. All passed locally. No real speech latency, interruption quality, carrier behavior, provider handshake or billing has been measured.

When a live trial is separately authorized and funded, follow the [one-turn checklist](PHASE-04-RELAY-PROBE.md). Check the test line, TLS routing, signature URL and event shapes before interpreting a sample. Verify that the caller heard the fixed reply. Keep the live test isolated from real cases and approvals.

**Recall question** — Why can a reconnect retain the proposal but lose the draft? The case owns submitted revisions. The socket session owns unconfirmed speech.
