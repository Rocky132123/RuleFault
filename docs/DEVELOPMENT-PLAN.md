# Development plan | 2026-12-27

## Goal
Build one reliable Twilio Track 1 voice workflow: worker reports a verified numeric blocker; conflict is detected; authorized owner confirms a feasible revision; final case status is recorded.

## Phases
1. **Foundation:** review Rust baseline, tests, CI, docs.
2. **Constraint model:** persisted case/rule identifiers, ownership, provenance, versions, validation; mathematical check for a deliberately restricted domain.
3. **Resolution state machine:** propose, verify, authorized accept/decline, no-response, escalation, idempotency.
4. **Twilio voice:** Axum/Tokio WSS Conversation Relay, inbound and permissioned outbound calls, barge-in, reconnect behavior.
5. **LLM gateway:** typed extraction with read-back confirmation; guard against prompt injection, unknown units, ambiguity.
6. **Persistence and dashboard:** PostgreSQL transactions, audit history, read-only live visualization.
7. **Evaluation + submission:** 100+ scenario tests where feasible, measured p50/p95, real phone tests, public MIT repository, under-three-minute demo and judge access.

   - 5D.1 prepared the 100 scenarios. [5D.1B](phases/PHASE-05D1B-REVIEW-SAFETY.md) protects the review records. Genuine human review and an authorized freeze come before any holdout inference in 5D.2.
   - [5E](phases/PHASE-05E-VOICE-ORCHESTRATION.md) joins the Phase 4 voice workflow and Phase 5 gateway in an offline simulation. The Phase 4 live gate stays open. Phase 6 keeps its original scope.

## Acceptance gates
- Stage 1: `cargo test` reproducible on clean checkout; statuses are honest.
- Stage 2: mutually exclusive constraints return a machine-checkable conflict; all model inputs are confirmed.
- Stage 3: unauthenticated actor cannot approve; double approval cannot change state twice; expired cases escalate.
- Stage 4: actual Twilio call completes real backend action with measured interruption behavior.
- Stage 5: judge tests pass without developer intervention.

## Architecture decisions
- Rust domain core is independent of transport and external model provider.
- `Conversation Relay` selected for STT/TTS/interruptions and text WebSocket bridging.
- Z3 is **planned**, not implemented in the starter: simple arithmetic checks are the current baseline only.
- A SAT result means encoded constraints are consistent, not that an industrial process is safe or legal.
- Safety-critical deviations must never be offered as automatic negotiation options.
- Twilio $25 credit is not a guarantee of free deployment or judge-period uptime.
