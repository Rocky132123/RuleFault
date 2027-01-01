# Phase 5E · Offline voice conversation orchestration · 2027-01-01

**Problem and acceptance test.** The gateway can interpret one finished sentence, but a phone call also has unfinished speech, interruptions, silence, repeated events and answers that arrive too late. Accept this milestone when a text simulation completes a call through those conditions, silence and partial speech never confirm anything, an old answer cannot replace a newer one, and two calls never share data. No Twilio credit, audio, paid service or download is allowed.

**Numbering.** The [development plan](../DEVELOPMENT-PLAN.md) already uses Phase 6 for the database and dashboard. This work joins the Phase 4 voice workflow to the Phase 5 gateway, so it is Phase 5E. It is stacked on [PR #6](https://github.com/Rocky132123/RuleFault/pull/6).

## 1. What changed

| Capability | Before | Now |
| --- | --- | --- |
| Extraction checks, clarification, numbered read-back | `Gateway` and `Intake` | Reused |
| Session and turn identity | None | Typed session IDs, turn and draft revision numbers |
| Interruption | Revoked gateway work | Also cancels the agent response and resumes the conversation |
| Silence and retry limits | None | Configurable limits on a supplied clock |
| Repeated or late events | Late provider answers only | Repeated, late, malformed and foreign events are counted and ignored |
| Several calls | None | A bounded switchboard that forgets ended calls |
| Demonstration | Fixed script | Interactive and scripted simulation |

## 2. Why it matters

A worker may say "wait, I said 150" while the agent reads back 120. If the old read-back stays valid, or a slow answer restores 120, the report is wrong even though every sentence was understood. These are timing faults, so they need tests that control time.

## 3. How it works

```mermaid
flowchart LR
    C[Simulated caller] --> E[Event plus current time]
    E --> V[Voice controller]
    V -->|finished text| G[Existing gateway checks]
    V -->|Extract| P[Provider: rules, mock or Ollama]
    P -->|untrusted answer| V
    V -->|Say| S[Fixed wording]
    V -->|Confirmed by caller| F[Factory case, all inputs unconfirmed]
    O[Separate simulated owners] --> F
    F --> A[Capacity assessment]
```

`Voice::handle` takes an event and the time. It returns effects such as `Say`, `StopPlayback` and `Extract`. It never reads a clock, opens a socket or starts a task. The driver does that.

```mermaid
stateDiagram-v2
    [*] --> Initializing
    Initializing --> Speaking: started
    Speaking --> Listening: greeting finished
    Speaking --> AwaitingClarification: question finished
    Speaking --> AwaitingConfirmation: read-back finished
    Listening --> Processing: finished speech
    AwaitingClarification --> Processing: finished speech
    AwaitingClarification --> Speaking: short answer
    AwaitingConfirmation --> Completed: current number confirmed
    AwaitingConfirmation --> Processing: correction
    Processing --> Speaking: answer, failure or timeout
    Speaking --> Interrupted: caller talks
    Processing --> Interrupted: caller talks
    AwaitingConfirmation --> Interrupted: caller talks
    Interrupted --> Processing: finished speech
    Interrupted --> Speaking: silence or local answer
    Speaking --> Completed: retry, silence or time limit
    Listening --> Disconnected: connection lost
```

Any open state can end through hang-up or disconnection. The diagram shows one disconnection arrow to stay readable.

### An ordinary call

```mermaid
sequenceDiagram
    participant C as Caller
    participant V as Voice controller
    participant P as Provider
    participant O as Simulated owners
    C->>V: We need 120 units
    V->>P: Extract, turn 1
    P-->>V: units 120
    V->>C: How many units can you make per hour?
    C->>V: Twenty per hour
    V->>P: Extract, turn 2
    P-->>V: rate 20
    V->>C: How many production hours are available?
    C->>V: five
    Note over V: Short answer, no provider needed
    V->>C: 120 units, 20 per hour, 5 hours. Say confirm report 1
    C->>V: confirm report 1
    V->>O: Report with three unconfirmed inputs
    O->>O: Each owner confirms separately
```

### An interruption and a late answer

```mermaid
sequenceDiagram
    participant C as Caller
    participant V as Voice controller
    participant P as Provider
    V->>C: 120 units... say confirm report 1
    C->>V: (talks over the agent)
    Note over V: Cancel response, revoke report 1, keep 120, 20, 6
    C->>V: Actually it's 130 units
    V->>P: Extract, turn 2
    C->>V: Wait, I said 150 units
    Note over V: Turn 2 cancelled
    V->>P: Extract, turn 3
    P-->>V: units 150
    V->>C: 150 units... say confirm report 2
    P-->>V: units 130, turn 2
    Note over V: Ignored as superseded
```

**Cancelling and ignoring are both needed.** Cancelling tells the waiting request to stop, which saves work. It cannot prove that the provider stopped or that an answer is not already on its way. Ignoring an answer whose session, turn or draft no longer matches is what protects the data. The gateway's private ticket makes the final check.

### Transcript rules

Speech recognition output is a guess about sound. It becomes domain data only after it is finished, extracted, checked by Rust, read back and confirmed.

| Event | Result |
| --- | --- |
| Partial | Stored only to detect repeats. Delays the silence timer. Changes no amount and confirms nothing |
| Final | Processed once per utterance number |
| Repeated number | Ignored, even with different words |
| Lower number | Ignored as out of order |
| Same words, new number | Processed |
| Empty | Ignored |
| Over 2,048 bytes | Refused without reading, any read-back is revoked |

### Time limits

| Limit | Default | When it passes |
| --- | ---: | --- |
| Silence | 8 s | "Are you still there?" and the current question or a newly numbered read-back. The third silence ends the call |
| Provider | 8 s | Ask the caller to say it again. The late answer is ignored |
| Agent response | 30 s | Treated as silence, so a lost playback marker cannot hang the call |
| Whole call | 10 min | Ends the call |
| Failed turns | 3 in a row | Ends the call and suggests contacting a supervisor |

These are starting values for testing, not findings from callers. The recorded CPU model took 2,414 ms at p95 and about 6 seconds on its first request, so 8 seconds leaves some room. An overdue limit is always applied before a new event, so a late answer cannot beat its own timeout. Silence revokes the read-back and never confirms. Requests are not resent automatically.

### Authority

| Stage | Who or what | Status |
| --- | --- | --- |
| Extracted | Provider | Untrusted suggestion |
| Draft | Rust checks | Positive whole amounts with the right units |
| Caller-confirmed | `confirm report N`, current number, after the read-back finished | A report with three unconfirmed inputs |
| Owner-confirmed | Three separate owners | Simulated, no authentication |
| Assessed | Domain engine | States a shortage or a fit. Grants no permission |
| Changed and approved | Existing proposal and resolution steps | Outside this controller |

"Yes" does not confirm, as in Phase 5C. The controller has no function that approves, proposes or changes a case.

## 4. Code walkthrough

1. Open [voice/mod.rs](../../probe/voice/mod.rs). `Event` lists what can happen and `Effect` lists what the driver must do. `Voice::handle` matches one against the other.
2. `state` calculates the state from facts such as "a response is playing". Nothing stores it separately, so it cannot disagree.
3. `final_text` drops repeats, treats speech over a response as an interruption, then calls `Gateway::start`.
4. `Work` holds one provider request. `provider` checks the session, turn and draft revision of its `Reply`, then calls `Gateway::finish`.
5. `expire` applies overdue limits. `Switchboard` holds separate `Voice` values and removes ended ones.
6. [speech.rs](../../probe/voice/speech.rs) turns typed results into fixed sentences. [rules.rs](../../probe/voice/rules.rs) is the small offline provider. [relay.rs](../../probe/voice/relay.rs) maps documented Twilio messages.
7. [examples/voice.rs](../../probe/examples/voice.rs) is the simulation and [tests/voice.rs](../../probe/tests/voice.rs) holds the tests.

Existing code changed in two small ways. [gateway.rs](../../probe/simulation/gateway.rs) splits `turn` so a caller can receive the request instead of waiting for it, and adds `need`, which reports the next question without wording. Number helpers moved from `evidence.rs` to [spoken.rs](../../probe/simulation/spoken.rs) so both providers share them. Their logic is unchanged and the saved replay still scores 181/192.

### Run it

```powershell
.\voice-demo.cmd
.\voice-demo.cmd --script
.\voice-demo.cmd --script --debug
.\voice-demo.cmd --timing
.\voice-demo.cmd --local
```

Type what the caller says, or `/help` for commands. Try `/interrupt Wait, I said 150 units.` during a read-back. `/slow TEXT` holds an answer, and `/timeout` or `/deliver` then shows what happens to it. `/new` and `/call 1` switch between separate calls. `--debug` shows state, turn, revision, pending turn, expected field, confirmable number and ignored events. It shows no transcript text. `--local` needs Ollama already running with the installed model.

## 5. Concepts

- **Enum and pattern matching.** `Event` is a closed list. `match` must cover every case, so adding an event without handling it fails to compile.
- **State machine.** Each situation allows certain next steps. A confirmation counts in one state only.
- **Ownership and borrowing.** `handle` takes `&mut self`, so only one event can change a call at a time. `Event::Provider` owns its reply, which is consumed once.
- **Trait and dependency injection.** `Provider` describes what a provider must do. Tests pass in fixed rules, a hostile provider or one that never answers.
- **Error handling.** A failed extraction is an ordinary `Result`. It becomes a spoken explanation and the draft stays.
- **Event-driven programming.** The controller waits for events and returns effects. It does not control when they arrive.
- **Idempotency.** Receiving the same event twice has the effect of receiving it once.
- **Race condition.** A correction and an old answer can arrive in either order. Identity checks make the result the same.
- **Cancellation and asynchronous responses.** An `async` request can finish after its question stopped mattering.
- **Deterministic testing.** Time is a number passed in. Ten simulated minutes take microseconds and give the same result every run.
- **Voice AI architecture.** Speech becomes text, text becomes a checked draft, and the draft becomes speech. Here only the middle runs.

## 6. Alternatives and trade-offs

| Choice | Alternative | Reason and cost |
| --- | --- | --- |
| Controller without input or output | Async tasks with timers and channels | Every race can be tested in order. A live adapter must still supply timers and sockets |
| Calculated state | Stored state field | Cannot drift. Slightly more work per call |
| Keep `confirm report N` | Accept "yes" | Shows which version the caller means. Less natural |
| Confirm only after the read-back finishes | Accept during playback | The caller has heard every amount. Needs a reliable playback marker |
| Ask again after an interrupted question | Apply a bare number to it | Keeps the Phase 5 rule that an interrupted question has no agreed answer. Costs one more turn |
| Fixed sentences | Generated wording | Amounts and limits cannot be reworded. Less variety |
| Small rule provider | More fixed phrases | Accepts free typing. Its grammar is narrow |

## 7. Errors and fixes

- Clippy reported `error: unused import: mock::Mock` and `error: function mentions is never used` (backticks removed), because tests and examples compile shared files separately. Both places now have a narrow `allow` with a reason.
- One new test failed with `left: [NotStarted, NotStarted]`, `right: [NotStarted]`. The test was wrong. A tick before the call starts is also ignored and counted.
- Disabling the time-limit check made a test loop forever. The run was stopped and the source restored. The loop now fails after 500 steps.
- After switching calls, the demo showed "agent response cancelled" for an ordinary answer, and printed a late answer under the wrong call. The controller had kept the calls apart. The demo now tracks playback per call and labels late output.
- The demo test build reported `warning: field local is never read` (backticks removed). The local-model branch is now compiled in a form that reads it, and the affected checks passed again.

## 8. Tests and measurements

Windows, Rust 1.101.0. The baseline at 5093565 passed 137 tests. `.\check-offline.cmd --workspace-tools` then exited 0 with formatting and Clippy clean. **166 passed, 0 failed, 0 ignored, 0 filtered**. That is the earlier 137 and 29 new [voice tests](../../probe/tests/voice.rs). All earlier demonstrations ran.

The new tests cover the full life of a call, partial, repeated, late, empty and oversized speech, short answers, estimates, conflicts, wrong units, corrections, rejection and cancellation. They cover interruption while speaking, processing and awaiting confirmation, late and duplicated answers, provider and silence limits, retries, disconnection, 50 separate calls, injected instructions, a hostile provider, owner separation and the documented Twilio messages. All phrases were invented for this work. No holdout conversation was used.

Four safeguards were disabled in turn and restored. Each change made one or two tests fail: applying overdue limits first, treating speech over playback as an interruption, dropping repeated speech, and revoking the read-back on silence.

`--timing` measured the controller alone, 1,000 calls in one unoptimized debug build on the development laptop, using Rust's monotonic clock and nearest rank.

| Operation | p50 µs | p95 µs |
| --- | ---: | ---: |
| Start and greeting | 4.2 | 7.8 |
| Partial transcript | 1.0 | 1.8 |
| Finished speech to provider request | 15.4 | 28.6 |
| Provider answer to agent text | 22.0 | 34.3 |
| Short answer to read-back | 13.8 | 24.1 |
| Interruption | 0.7 | 1.3 |
| Late answer rejected | 1.8 | 3.0 |
| Repeated speech rejected | 1.9 | 3.4 |
| Timeout recovery | 8.8 | 17.1 |
| Whole scripted call | 161.0 | 254.4 |

| Kind of time | Status |
| --- | --- |
| Controller processing | Measured above |
| Simulated waiting | Set by tests, not a measurement |
| Local model inference | Historical 2,138 ms p50 and 2,414 ms p95 from Phase 5C. Not measured again |
| Speech recognition, network, telephone | Not available |

One manual smoke test used the already installed Qwen3 4B model through `--local` with four invented caller sentences. The call ended confirmed at 64 units, 16 per hour and 5 hours. Three sentences reached the model and the confirmation stayed local. One successful call shows that the adapter connects. It says nothing about accuracy.

The holdout fingerprint was `3864fd3c9dc38fa08b98953319ea0a4c02e06572aafc12c962e51ace735882ca` before and after. Human review remained 0 of 100 and the dataset unfrozen.

## 9. Limits and what live calls still need

- This is a text simulation. `StopPlayback` is an instruction. No audio has been played or stopped.
- [Twilio's message reference](https://www.twilio.com/docs/voice/conversationrelay/websocket-messages), checked 2027-01-01, shows no sequence number on prompts. `relay.rs` numbers them on arrival, so it cannot recognize a duplicate sent by the network.
- The reference does not document a silence message. A live adapter must run its own timer and call `Tick`.
- Confirmation depends on knowing when the agent finished speaking. The message format for that is not in the page checked, so it is not mapped. It must be observed on a live call first. Until then a live adapter would refuse every early confirmation and ask again.
- With application reconnect enabled, Twilio can replay buffered events on a new socket. This controller starts a fresh call. Replay is not handled.
- Speech replaced before its answer arrives is discarded. The agent asks again for anything missing.
- The rule provider understands a narrow set of English sentences. It measures nothing about language understanding.
- There is no authentication, storage or real owner. Calls live in memory.
- The live adapter also needs the signed WebSocket from Phase 4, outgoing text with its interruption settings, a test number, approved credit and authorization.

### Troubleshooting

| Symptom | Reason |
| --- | --- |
| "I can't take that confirmation" | The number is old, or the read-back was interrupted or unfinished. Use the number just given |
| "Sorry, I didn't get that" | Name the unit, such as `120 units`. To change a value, say `actually 130 units` |
| "No open call" | The call ended. Use `/new` |
| `--local` says it took too long | Ollama is not running or the model is missing |
| A package is missing offline | Fetch the locked dependencies once while online |

Next, resume human review. After credit approval, run the Phase 4 one-turn trial and record the real order of playback and interruption messages before writing a live adapter.

## 10. Hackathon judging and recall

| [Criterion](https://twilio.devpost.com/) | What judges can verify and what remains open |
| --- | --- |
| Technological Implementation | Run `--script` to see interruptions, races and limits. Live Conversation Relay integration is pending |
| Design | Short questions, one at a time, and clear recovery. No caller has tried it |
| Potential Impact | The demo catches a 30-unit shortage before work starts. Savings are unmeasured |
| Innovation/Idea | Callers can interrupt freely while decisions stay with owners |
| Presentation | The interruption script runs in seconds without an account. A recorded phone call is still needed |

**30-second explanation.** People interrupt, hesitate and go quiet. The controller gives every turn a number and every read-back a version. When the caller talks over the agent, the old read-back stops counting. If a slow answer arrives for an earlier turn, it is ignored. Silence never means yes. Even a confirmed report waits for its owners.

**Why not trust a partial transcript?** Recognition can still revise it. "Confirm" might become "confirm nothing yet".

**Why check the turn if the request was cancelled?** The answer may already be on its way. Cancellation saves work and the check protects the data.

**Why pass the time in?** Tests can reach any deadline at once, and the order of events is exact.

**Why does silence issue a new read-back number?** The caller may have missed the first one. A new number ties the confirmation to what was heard last.

**What stops a model from approving a change?** It can return only readings. The approval function belongs to the domain case, needs a separate owner and is never called by the controller.

**How would you connect this to Twilio?** Translate each message to an event, run a timer for `Tick`, and send `Say` as text. First confirm on a live call how the end of playback is reported.

## Completion check

- [x] Implementation meets the stated acceptance conditions.
- [x] Required tests and measurements are complete and recorded.
- [x] All ten topics are covered.
- [x] The phase log, changelog and current status agree.
