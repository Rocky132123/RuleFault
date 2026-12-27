# ConversationRelay probe · 2026-12-27 · live gate open

The only question here is whether a caller can say “test” and hear a fixed reply. The standalone [probe crate](../../probe/) has its own manifest and lockfile. It has no route into RuleFault, no approval action and no dependency on the domain crate. A Twilio signature authenticates a request under a shared secret. It cannot establish the identity or authority of a person speaking.

The [offline simulation](PHASE-04-OFFLINE.md) exercises CommonGround separately through a development dependency. The normal probe binary still has no access to the domain engine.

## Local demonstration

In `probe/`, run `cargo test synthetic_loopback_handshake_and_reply -- --nocapture`. A synthetic client opens an actual loopback WebSocket after trying missing and invalid signatures. It supplies setup, simulated speech events and a final prompt. The test verifies a fixed text reply. It then sends an agent-speaking event. Timings printed by this test measure a synthetic socket exchange only.

Axum upgrades an HTTP connection into a WebSocket. Each socket has its own Rust `Turn` struct. Its `Option<Instant>` fields stay empty until evidence arrives. `Instant` measures elapsed time without depending on a wall clock. A `match` chooses one of four actions. Ignore partial prompts, reply once, record a sample or abort on invalid sequencing. Interrupted or missing speaker markers must never be reported as a zero delay. The probe stops after 90 seconds. It logs neither message bodies nor call or phone identifiers.

## One live inbound trial, still required

1. Check account access, ConversationRelay onboarding, permitted test number, credits and charges. Use a dedicated test line and synthetic speech. Disable request inspection or recording on the tunnel. Never paste an auth token in a command, repository or chat.
2. From `probe/`, supply the account auth token as `TWILIO_AUTH_TOKEN` through a local secret manager and set `RELAY_HOST` to the public DNS name only. Run `cargo run --locked`. Forward public TLS WebSocket traffic to `127.0.0.1:8080/relay`, preserving the signature header. The adapter checks a fixed query-free GET URL using RustCrypto HMAC-SHA1 and Base64. A wrong host, path or trailing slash can cause HTTP 403. Keep verification enabled. A static URL signature does not prevent replay. Restrict exposure to the trial.
3. Copy [inbound.xml](../../probe/inbound.xml) to a test TwiML Bin, substitute that DNS name and route the test number there for the trial. No outgoing-call code is included.
4. Call once. Wait until the greeting ends, say “test” once, listen for “Test received. No production change was made.” Then hang up, restore the original routing and stop the tunnel.
5. Record only the date, whether the reply was heard, and the two millisecond values. `speaker_gap_ms` spans observed caller-speaking off to agent-speaking on. `final_prompt_to_agent_ms` starts when the final prompt arrives. Both use event arrival at the server and include network jitter. Neither directly measures sound at the handset. A missing event, incomplete sample or unverified reply leaves the gate open.

Check [Twilio onboarding](https://www.twilio.com/docs/voice/conversationrelay/onboarding), [speaker event subscription](https://www.twilio.com/docs/voice/twiml/connect/conversationrelay) and [message formats](https://www.twilio.com/docs/voice/conversationrelay/websocket-messages). Confirm actual event shapes and ordering on the live connection. Stop here until a live trial succeeds.

## Original Windows probe build notes

With Rust 1.101.0, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` passed separately at the repository root (24 tests) and inside the probe (3 tests). The local socket test passed, including missing and invalid signature checks. The deterministic timing test used invented 40 ms and 30 ms intervals to verify the arithmetic. There has been no live call, TLS handshake with Twilio or live latency measurement.

The first attempt reported `error: error calling dlltool 'dlltool.exe': program not found`. The bundled tool then reported `dlltool could not create import library` and `CreateProcess`. Use a matching MinGW-w64 GNU binutils installation with both dlltool and as on the process PATH. The local test used MSYS2 binutils from a temporary ignored build directory. No binaries are committed.
