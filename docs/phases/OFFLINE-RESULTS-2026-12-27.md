# Offline verification · 2026-12-27

Windows, Rust 1.101.0. Ran `check-offline.cmd --workspace-tools` from the project root. Exit code 0. No credentials, tunnel, real speech or Twilio traffic. Both crates passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Both examples exited successfully. Cargo used cached dependencies.

The following lines were captured from this run. Build paths, empty test targets and compilation progress were omitted. The elapsed times are local test durations. They cannot measure phone latency.

```text
test constraints::tests::construction_preserves_kind_at_numeric_limits ... ok
test constraints::tests::generation_cannot_wrap_and_revalidate_old_reviews ... ok
test constraints::tests::reject_zero_for_each_kind ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test changing_units_of_measure_is_rejected_without_consuming_a_version ... ok
test another_input_changing_invalidates_review ... ok
test every_input_needs_explicit_confirmation ... ok
test history_preserves_ids_authors_sources_and_decisions ... ok
test confirmed_rate_correction_can_reveal_a_new_conflict ... ok
test superseded_proposal_cannot_be_approved_or_used_as_edit_base ... ok
test duplicate_ids_or_dimensions_are_ambiguous ... ok
test owner_may_submit_but_must_approve_separately ... ok
test repeated_approval_is_never_appended ... ok
test reporter_cannot_approve_and_other_owner_cannot_edit ... ok
test proposed_hours_do_not_change_confirmed_outcome ... ok
test unknown_constraint_and_cross_case_decision_fail ... ok
test check_many_small_models_against_direct_capacity ... ok
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test decline_then_retry ... ok
test exact_fit ... ok
test no_shortcut ... ok
test round_up ... ok
test still_impossible ... ok
test wide_product ... ok
test shortage ... ok
test no_self_approval ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test bad_clock_and_deadline_overflow_leave_no_partial_effect ... ok
test bounded_escalation_never_auto_approves ... ok
test approval_confirms_once_and_replay_returns_original_outcome ... ok
test clock_poll_is_idempotent_and_does_not_skip_reminders ... ok
test polling_empty_or_approved_case_produces_no_extra_events ... ok
test stale_inputs_win_over_timeout_and_fresh_proposals_wait_for_rate_confirmation ... ok
test unrelated_rate_edit_invalidates_approval_even_before_confirmation ... ok
test late_answer_cannot_be_backdated ... ok
test exact_deadline_belongs_to_expiry_and_old_round_stays_closed ... ok
test rejection_is_final_for_revision_including_through_phase_two_api ... ok
test requires_a_feasible_hours_change_for_a_confirmed_conflict ... ok
test replacement_cannot_receive_old_decision ... ok
test reporter_and_other_owner_cannot_decide_or_forge_owner ... ok
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
t=0s round=0 Pending
t=1s round=0 Approved
Capacity only: Feasible
t=0s round=0 Pending
t=1s round=0 Rejected
Capacity only: Conflict { case: CaseId(1), inputs: [(ConstraintId(1), 1), (ConstraintId(2), 1), (ConstraintId(3), 1)], check: Check { shortfall: 40, minimum_hours: 5 } }
t=0s round=0 Pending
t=10s round=0 Expired
t=10s round=1 Pending
t=20s round=1 Expired
t=20s round=2 Pending
t=30s round=2 Expired
t=30s round=2 Unresolved
Capacity only: Conflict { case: CaseId(1), inputs: [(ConstraintId(1), 1), (ConstraintId(2), 1), (ConstraintId(3), 1)], check: Check { shortfall: 40, minimum_hours: 5 } }
test tests::interrupt_invalidates_a_timing_trial_before_playback ... ok
test tests::missing_speech_events_cannot_generate_a_measurement ... ok
test tests::measures_one_gap_and_ignores_duplicates ... ok
test tests::synthetic_loopback_handshake_and_reply ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
test changed_inputs_invalidate_spoken_confirmation ... ok
test unanswered_request_expires_without_spoken_authority ... ok
test speech_never_decides_and_owner_rejection_survives_reconnection ... ok
test only_final_prompts_after_setup_are_consumed ... ok
test malformed_ambiguous_or_insufficient_hours_create_no_revision ... ok
test cancellation_corrections_and_interrupts_discard_old_readbacks ... ok
test correcting_hours_before_confirmation_submits_only_the_last_value ... ok
test loopback_reconnect_drops_drafts_and_deduplicates_submitted_requests ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
Synthetic caller: status
Relay: "Short by 40 units. At least 5 hours are needed."
Synthetic caller: request four hours
Relay: "That would still leave a shortage. At least 5 hours are needed."
Synthetic caller: request five hours
Relay: "I heard 5 hours. Say confirm 5 hours to request owner review, or cancel."
Synthetic caller: confirm 5 hours
Relay: "Request pending owner review. No operational permission was granted."
Synthetic caller: approve
Relay: "Request pending owner review. No operational permission was granted."
Separate simulated owner confirmed the hours. Retry recorded no extra transition. Capacity only, no permission to operate.
```

## Earlier runs and fixes in this iteration

- The first domain run passed all 37 tests and the three-path demo.
- A concurrent probe compilation started before Cargo discovered the new library target. It reported ``error[E0433]: cannot find module or crate `relay_probe` in this scope`` and ``warning: unused dependency `rulefault``. After the library and development targets were in place, the probe passed formatting, Clippy, 3 probe tests, 7 simulation tests and the example. Two further tests cover interrupted timing and corrected hours.
- The first Windows launcher failed with `running scripts is disabled on this system`. Replaced it with a command file and kept the PowerShell policy unchanged. The results above are from that replacement.
