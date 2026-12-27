# Phase 1 · Factory decision engine · 26 Dec 2026

## What changed
The first local Rust implementation takes four numbers and simulates a request for more time. Read src/main.rs for the example, src/lib.rs for the decisions, and tests/factory.rs for the checks.

## Walkthrough
1. Job::check multiplies 20 units per hour by 3 hours. Capacity is 60. A 100-unit order falls short by 40. Division rounded up gives the minimum whole hours, 5. The product uses 64 bits so two 32-bit inputs fit. Saturating subtraction keeps spare capacity from producing a negative shortage.
2. Case::open starts in Blocked. A four-hour proposal still leaves 20 units missing, so Case::propose rejects it. Five hours puts the request in Pending and returns the supervisor role.
3. Case::decide rejects the worker role. A supervisor can decline, returning the case to Blocked, or accept after another feasibility check. A second approval fails because the state has changed.
4. The example program simulates both roles. No person has been contacted. Real identity checks must happen before a role reaches this code.

## Why this design
One fixed production rate needs only arithmetic. More complex scheduling constraints may justify Z3 later. NonZeroU32 prevents an invalid zero rate. Private case fields keep callers from directly rewriting the decision. Data disappears on exit. No real shifts, downtime, voice, database or identity provider are represented.

## Evidence and revision
All eight integration tests passed on Linux with Rust 1.85.1 and on Windows with Rust 1.101.0. The four-hour run rejected the revision. The five-hour run rejected worker approval then accepted simulated supervisor approval. A zero rate exited with code 2.

## Explain it to a judge
A worker has three hours to finish an order that needs five. RuleFault explains the missing 40 units. CommonGround sends a feasible revision to the supervisor for a decision. The demo keeps arithmetic and permission separate.

## Recall
Why does a five-hour proposal stay pending? It satisfies capacity, but the person responsible for the deadline still has to approve it.

Next milestone is one live call with a confirmed spoken report.
