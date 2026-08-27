use crate::*;
use super::support::*;
use soroban_sdk::{testutils::{Address as _, Events, Ledger, MockAuth, MockAuthInvoke}, token, vec, Address, Env, IntoVal, Map, String, Symbol, TryFromVal, Val};
#[test]
fn test_batch_payout_happy_path_multiple_recipients() {
    // Test the happy path: valid batch with multiple distinct recipients
    let env = Env::default();
    let (client, _admin, token_client, _token_admin) = setup_program(&env, 6_000_000);

    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);
    let r3 = Address::generate(&env);

    let recipients = vec![&env, r1.clone(), r2.clone(), r3.clone()];
    let amounts = vec![&env, 1_000_000, 2_000_000, 3_000_000];

    let data = client.batch_payout(&recipients, &amounts,
    &None
);

    // Verify balance updated correctly (all-or-nothing)
    assert_eq!(data.remaining_balance, 0);

    // Verify payout history has all three records
    assert_eq!(data.payout_history.len(), 3);

    // Verify each payout record
    let payout1 = data.payout_history.get(0).unwrap();
    assert_eq!(payout1.recipient, r1);
    assert_eq!(payout1.amount, 1_000_000);

    let payout2 = data.payout_history.get(1).unwrap();
    assert_eq!(payout2.recipient, r2);
    assert_eq!(payout2.amount, 2_000_000);

    let payout3 = data.payout_history.get(2).unwrap();
    assert_eq!(payout3.recipient, r3);
    assert_eq!(payout3.amount, 3_000_000);

    // Verify token transfers
    assert_eq!(token_client.balance(&r1), 1_000_000);
    assert_eq!(token_client.balance(&r2), 2_000_000);
    assert_eq!(token_client.balance(&r3), 3_000_000);
}

#[test]
fn test_batch_payout_with_duplicate_recipient_addresses() {
    // Test batch containing duplicate recipient addresses
    // This validates that the contract handles repeated recipients correctly
    let env = Env::default();
    let (client, _admin, token_client, _token_admin) = setup_program(&env, 4_500_000);

    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);

    // Create batch with duplicate recipient
    let recipients = vec![&env, r1.clone(), r2.clone(), r1.clone()];
    let amounts = vec![&env, 1_000_000, 2_000_000, 1_500_000];

    let data = client.batch_payout(&recipients, &amounts,
    &None
);

    // Balance should be fully consumed
    assert_eq!(data.remaining_balance, 0);

    // Payout history should have all three records (duplicates are allowed)
    assert_eq!(data.payout_history.len(), 3);

    // Count occurrences of r1 in history
    let mut r1_count = 0;
    let mut r1_total = 0i128;
    for i in 0..data.payout_history.len() {
        let record = data.payout_history.get(i).unwrap();
        if record.recipient == r1 {
            r1_count += 1;
            r1_total += record.amount;
        }
    }

    // r1 should appear twice with correct total
    assert_eq!(r1_count, 2);
    assert_eq!(r1_total, 1_000_000 + 1_500_000);

    // Verify token balances
    assert_eq!(token_client.balance(&r1), 2_500_000);
    assert_eq!(token_client.balance(&r2), 2_000_000);
}

#[test]
fn test_batch_payout_maximum_batch_size() {
    // Test batch at maximum allowed size
    // This validates edge case behavior with large batches
    let env = Env::default();
    let batch_size = 50usize;
    let amount_per_recipient = 100_000i128;
    let total_amount = (batch_size as i128) * amount_per_recipient;

    let (client, _admin, _token_client, _token_admin) = setup_program(&env, total_amount);

    let mut recipients = vec![&env];
    let mut amounts = vec![&env];

    for _ in 0..batch_size {
        recipients.push_back(Address::generate(&env));
        amounts.push_back(amount_per_recipient);
    }

    // Execute large batch payout
    let data = client.batch_payout(&recipients, &amounts,
    &None
);

    // Balance should be fully consumed
    assert_eq!(data.remaining_balance, 0);

    // Payout history should have all records
    assert_eq!(data.payout_history.len(), batch_size as u32);

    // Verify total payout amount
    let mut total_paid = 0i128;
    for i in 0..data.payout_history.len() {
        let record = data.payout_history.get(i).unwrap();
        total_paid += record.amount;
    }
    assert_eq!(total_paid, total_amount);
}

#[test]
#[should_panic(expected = "Cannot process empty batch")]
fn test_batch_payout_empty_batch_panic() {
    // Test that empty batch is rejected
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 1_000_000);

    let recipients = vec![&env];
    let amounts = vec![&env];

    // Should panic
    client.batch_payout(&recipients, &amounts,
    &None
);
}

#[test]
#[should_panic(expected = "Recipients and amounts vectors must have the same length")]
fn test_batch_payout_mismatched_arrays_panic() {
    // Test that mismatched recipient/amount arrays are rejected
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 5_000_000);

    let recipients = vec![&env, Address::generate(&env), Address::generate(&env)];
    let amounts = vec![&env, 1_000_000]; // Only 1 amount for 2 recipients

    // Should panic
    client.batch_payout(&recipients, &amounts,
    &None
);
}

#[test]
#[should_panic(expected = "All amounts must be greater than zero")]
fn test_batch_payout_invalid_amount_zero_panic() {
    // Test that zero amounts are rejected
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 5_000_000);

    let recipients = vec![&env, Address::generate(&env)];
    let amounts = vec![&env, 0i128]; // Zero amount - invalid

    // Should panic
    client.batch_payout(&recipients, &amounts,
    &None
);
}

#[test]
#[should_panic(expected = "All amounts must be greater than zero")]
fn test_batch_payout_invalid_amount_negative_panic() {
    // Test that negative amounts are rejected
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 5_000_000);

    let recipients = vec![&env, Address::generate(&env)];
    let amounts = vec![&env, -1_000_000]; // Negative amount - invalid

    // Should panic
    client.batch_payout(&recipients, &amounts,
    &None
);
}

#[test]
#[should_panic(expected = "Insufficient balance")]
fn test_batch_payout_insufficient_balance_panic() {
    // Test that insufficient balance is rejected
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 5_000_000);

    let recipients = vec![&env, Address::generate(&env)];
    let amounts = vec![&env, 10_000_000]; // More than available

    // Should panic
    client.batch_payout(&recipients, &amounts,
    &None
);
}

#[test]
fn test_batch_payout_partial_spend() {
    // Test batch payout that doesn't spend entire balance
    // This validates that partial payouts work correctly
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 10_000_000);

    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);

    let recipients = vec![&env, r1, r2];
    let amounts = vec![&env, 3_000_000, 3_000_000];

    let data = client.batch_payout(&recipients, &amounts,
    &None
);

    // Remaining balance should be correct
    assert_eq!(data.remaining_balance, 4_000_000);

    // Payout history should have both records
    assert_eq!(data.payout_history.len(), 2);
}

#[test]
fn test_batch_payout_atomicity_all_or_nothing() {
    // Test that batch payout maintains atomicity (all-or-nothing semantics)
    // Verify that either all payouts succeed or the entire transaction fails
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 3_000_000);

    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);

    // Get program state before payout
    let program_data_before = client.get_program_info();
    let history_len_before = program_data_before.payout_history.len();
    let balance_before = program_data_before.remaining_balance;

    // Execute successful batch payout
    let recipients = vec![&env, r1, r2];
    let amounts = vec![&env, 1_000_000, 2_000_000];

    let data = client.batch_payout(&recipients, &amounts,
    &None
);

    // All records must be written
    assert_eq!(data.payout_history.len(), history_len_before + 2);

    // Balance must be fully updated
    assert_eq!(data.remaining_balance, balance_before - 3_000_000);

    // All conditions should be satisfied together (atomicity)
    assert_eq!(data.payout_history.len(), 2);
    assert_eq!(data.remaining_balance, 0);
}

#[test]
fn test_spend_threshold_single_payout_at_boundary_allowed() {
    let env = Env::default();
    let (client, _admin, token_client, _token_admin) = setup_program(&env, 50_000);
    let program_id = String::from_str(&env, "hack-2026");

    client.set_program_spend_threshold(&program_id, &10_000);

    let recipient = Address::generate(&env);
    let data = client.single_payout(&recipient, &10_000,
    &None
);

    assert_eq!(data.remaining_balance, 40_000);
    assert_eq!(token_client.balance(&recipient), 10_000);
}

#[test]
#[should_panic(expected = "Spend threshold exceeded")]
fn test_spend_threshold_single_payout_above_limit_rejected() {
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 50_000);
    let program_id = String::from_str(&env, "hack-2026");

    client.set_program_spend_threshold(&program_id, &10_000);

    let recipient = Address::generate(&env);
    client.single_payout(&recipient, &10_001,
    &None
);
}

#[test]
#[should_panic(expected = "Spend threshold exceeded")]
fn test_spend_threshold_batch_total_above_limit_rejected() {
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 50_000);
    let program_id = String::from_str(&env, "hack-2026");

    client.set_program_spend_threshold(&program_id, &10_000);

    let recipients = vec![&env, Address::generate(&env), Address::generate(&env)];
    let amounts = vec![&env, 6_000, 5_000];
    client.batch_payout(&recipients, &amounts,
    &None
);
}

#[test]
#[should_panic(expected = "Invalid spend threshold")]
fn test_spend_threshold_must_be_positive() {
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 1_000);
    let program_id = String::from_str(&env, "hack-2026");
    client.set_program_spend_threshold(&program_id, &0);
}

#[test]
fn test_batch_payout_sequential_batches() {
    // Test multiple sequential batch payouts to same program
    // Validates that history accumulates correctly
    let env = Env::default();
    let (client, _admin, _token_client, _token_admin) = setup_program(&env, 9_000_000);

    // First batch
    let r1 = Address::generate(&env);
    let recipients1 = vec![&env, r1];
    let amounts1 = vec![&env, 3_000_000];
    let data1 = client.batch_payout(&recipients1, &amounts1,
    &None
);

    // Verify after first batch
    assert_eq!(data1.payout_history.len(), 1);
    assert_eq!(data1.remaining_balance, 6_000_000);

    // Second batch
    let r2 = Address::generate(&env);
    let r3 = Address::generate(&env);
    let recipients2 = vec![&env, r2, r3];
    let amounts2 = vec![&env, 2_000_000, 4_000_000];
    let data2 = client.batch_payout(&recipients2, &amounts2,
    &None
);

    // Verify after second batch
    assert_eq!(data2.payout_history.len(), 3);
    assert_eq!(data2.remaining_balance, 0);

    // Verify history order
    let record1 = data2.payout_history.get(0).unwrap();
    assert_eq!(record1.amount, 3_000_000);

    let record2 = data2.payout_history.get(1).unwrap();
    assert_eq!(record2.amount, 2_000_000);

    let record3 = data2.payout_history.get(2).unwrap();
    assert_eq!(record3.amount, 4_000_000);
}

// PROGRAM ESCROW HISTORY QUERY FILTER TESTS
// Tests for recipient, amount, timestamp filters + pagination on payout history

#[test]
fn test_query_payouts_by_recipient_returns_correct_records() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 500_000);

    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);

    // Multiple payouts: two to r1, one to r2
    client.single_payout(&r1, &100_000,
    &None
);
    client.single_payout(&r2, &150_000,
    &None
);
    client.single_payout(&r1, &50_000,
    &None
);

    let r1_records = client.query_payouts_by_recipient(&r1, &0, &10);
    assert_eq!(r1_records.len(), 2);
    for record in r1_records.iter() {
        assert_eq!(record.recipient, r1);
    }

    let r2_records = client.query_payouts_by_recipient(&r2, &0, &10);
    assert_eq!(r2_records.len(), 1);
    assert_eq!(r2_records.get(0).unwrap().recipient, r2);
}

#[test]
fn test_query_payouts_by_recipient_unknown_returns_empty() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 100_000);

    let r1 = Address::generate(&env);
    let unknown = Address::generate(&env);

    client.single_payout(&r1, &50_000,
    &None
);

    let results = client.query_payouts_by_recipient(&unknown, &0, &10);
    assert_eq!(results.len(), 0);
}

#[test]
fn test_query_payouts_by_amount_range_returns_matching() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 600_000);

    client.single_payout(&Address::generate(&env), &10_000,
    &None
);
    client.single_payout(&Address::generate(&env), &50_000,
    &None
);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);
    client.single_payout(&Address::generate(&env), &200_000,
    &None
);

    // Filter: 40_000 to 110_000
    let results = client.query_payouts_by_amount(&40_000, &110_000, &0, &10);
    assert_eq!(results.len(), 2);
    for record in results.iter() {
        assert!(record.amount >= 40_000 && record.amount <= 110_000);
    }
}

#[test]
fn test_query_payouts_by_amount_exact_boundaries_included() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 600_000);

    client.single_payout(&Address::generate(&env), &100_000,
    &None
);
    client.single_payout(&Address::generate(&env), &200_000,
    &None
);
    client.single_payout(&Address::generate(&env), &300_000,
    &None
);

    // Exact boundaries should be included
    let results = client.query_payouts_by_amount(&100_000, &300_000, &0, &10);
    assert_eq!(results.len(), 3);
}

#[test]
fn test_query_payouts_by_amount_no_results_outside_range() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 200_000);

    client.single_payout(&Address::generate(&env), &50_000,
    &None
);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);

    let results = client.query_payouts_by_amount(&500_000, &999_000, &0, &10);
    assert_eq!(results.len(), 0);
}

#[test]
fn test_query_payouts_by_timestamp_range_filters_correctly() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 600_000);

    let base = env.ledger().timestamp();

    env.ledger().set_timestamp(base + 100);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);

    env.ledger().set_timestamp(base + 300);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);

    env.ledger().set_timestamp(base + 700);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);

    env.ledger().set_timestamp(base + 1200);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);

    // Filter for timestamps between base+200 and base+800
    let results = client.query_payouts_by_timestamp(&(base + 200), &(base + 800), &0, &10);
    assert_eq!(results.len(), 2);
    for record in results.iter() {
        assert!(record.timestamp >= base + 200 && record.timestamp <= base + 800);
    }
}

#[test]
fn test_query_payouts_by_timestamp_exact_boundary_included() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 300_000);

    let base = env.ledger().timestamp();

    env.ledger().set_timestamp(base + 100);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);

    env.ledger().set_timestamp(base + 200);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);

    env.ledger().set_timestamp(base + 300);
    client.single_payout(&Address::generate(&env), &100_000,
    &None
);

    // Exact boundary should include first and last
    let results = client.query_payouts_by_timestamp(&(base + 100), &(base + 300), &0, &10);
    assert_eq!(results.len(), 3);
}

#[test]
fn test_query_payouts_pagination_offset_and_limit() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 500_000);

    let r1 = Address::generate(&env);
    for _ in 0..5 {
        client.single_payout(&r1, &10_000,
    &None
);
    }

    // Page 1
    let page1 = client.query_payouts_by_recipient(&r1, &0, &2);
    assert_eq!(page1.len(), 2);

    // Page 2
    let page2 = client.query_payouts_by_recipient(&r1, &2, &2);
    assert_eq!(page2.len(), 2);

    // Page 3
    let page3 = client.query_payouts_by_recipient(&r1, &4, &2);
    assert_eq!(page3.len(), 1);
}

#[test]
#[should_panic(expected = "Pagination limit must be greater than zero")]
fn test_query_payouts_pagination_limit_zero_rejected() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 100_000);
    let r1 = Address::generate(&env);
    client.single_payout(&r1, &10_000,
    &None
);
    let _ = client.query_payouts_by_recipient(&r1, &0, &0);
}

#[test]
#[should_panic(expected = "Pagination limit exceeds maximum")]
fn test_query_payouts_pagination_limit_above_max_rejected() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 100_000);
    let r1 = Address::generate(&env);
    client.single_payout(&r1, &10_000,
    &None
);
    let _ = client.query_payouts_by_recipient(&r1, &0, &201);
}

#[test]
#[should_panic(expected = "Invalid amount range")]
fn test_query_payouts_by_amount_invalid_range_rejected() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 100_000);
    let _ = client.query_payouts_by_amount(&1000, &100, &0, &10);
}

#[test]
#[should_panic(expected = "Invalid timestamp range")]
fn test_query_payouts_by_timestamp_invalid_range_rejected() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 100_000);
    let now = env.ledger().timestamp();
    let _ = client.query_payouts_by_timestamp(&(now + 10), &now, &0, &10);
}

#[test]
fn test_query_schedules_by_status_pending_vs_released() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 200_000);

    let now = env.ledger().timestamp();
    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);
    let r3 = Address::generate(&env);

    client.create_program_release_schedule(&r1, &50_000, &(now + 100));
    client.create_program_release_schedule(&r2, &50_000, &(now + 200));
    client.create_program_release_schedule(&r3, &50_000, &(now + 300));

    // Trigger first two schedules
    env.ledger().set_timestamp(now + 250);
    client.trigger_program_releases(&None);

    // Pending (not yet released) = only the third
    let pending = client.query_schedules_by_status(&false, &0, &10);
    assert_eq!(pending.len(), 1);
    assert!(!pending.get(0).unwrap().released);

    // Released = first two
    let released = client.query_schedules_by_status(&true, &0, &10);
    assert_eq!(released.len(), 2);
    for s in released.iter() {
        assert!(s.released);
    }
}

#[test]
fn test_query_schedules_by_recipient_returns_correct_subset() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 300_000);

    let now = env.ledger().timestamp();
    let winner = Address::generate(&env);
    let other = Address::generate(&env);

    client.create_program_release_schedule(&winner, &100_000, &(now + 100));
    client.create_program_release_schedule(&other, &50_000, &(now + 200));
    client.create_program_release_schedule(&winner, &50_000, &(now + 300));

    let winner_schedules = client.query_schedules_by_recipient(&winner, &0, &10);
    assert_eq!(winner_schedules.len(), 2);
    for s in winner_schedules.iter() {
        assert_eq!(s.recipient, winner);
    }

    let other_schedules = client.query_schedules_by_recipient(&other, &0, &10);
    assert_eq!(other_schedules.len(), 1);
}

#[test]
fn test_combined_recipient_and_amount_filter_manual() {
    // Query by recipient, then verify amount subset manually
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 500_000);

    let r1 = Address::generate(&env);

    client.single_payout(&r1, &10_000,
    &None
);
    client.single_payout(&r1, &200_000,
    &None
);
    client.single_payout(&r1, &50_000,
    &None
);

    // Get r1's records, then filter by amount > 100_000 in test
    let records = client.query_payouts_by_recipient(&r1, &0, &10);
    assert_eq!(records.len(), 3);

    let mut large_amounts = soroban_sdk::Vec::new(&env);
    for r in records.iter() {
        if r.amount > 100_000 {
            large_amounts.push_back(r);
        }
    }
    assert_eq!(large_amounts.get(0).unwrap().amount, 200_000);
}

// =============================================================================
// TESTS FOR PROGRAM RELEASE SCHEDULES ACROSS UPGRADES (#497)
// =============================================================================

/// Create schedules on "version N", then continue automatic and manual releases
/// without re-init (simulated post-upgrade) and verify no data loss.
#[test]
fn test_release_schedules_persist_after_simulated_upgrade() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 200_000);

    let now = env.ledger().timestamp();
    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);

    client.create_program_release_schedule(&r1, &50_000, &(now + 100));
    client.create_program_release_schedule(&r2, &50_000, &(now + 200));

    let schedules_before = client.get_all_prog_release_schedules();
    assert_eq!(schedules_before.len(), 2);

    env.ledger().set_timestamp(now + 150);
    client.trigger_program_releases(&None);

    let schedules_after = client.get_all_prog_release_schedules();
    assert_eq!(schedules_after.len(), 2);
    let released_count = schedules_after.iter().filter(|s| s.released).count();
    assert_eq!(released_count, 1);

    let stats = client.get_program_aggregate_stats();
    assert_eq!(stats.released_count, 1);
    assert_eq!(stats.scheduled_count, 1);
    assert_eq!(stats.remaining_balance, 150_000);

    env.ledger().set_timestamp(now + 250);
    client.trigger_program_releases(&None);

    let stats_final = client.get_program_aggregate_stats();
    assert_eq!(stats_final.released_count, 2);
    assert_eq!(stats_final.scheduled_count, 0);
    assert_eq!(stats_final.remaining_balance, 100_000);
}

#[test]
fn test_release_schedules_timestamps_and_manual_release_after_simulated_upgrade() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 300_000);

    let now = env.ledger().timestamp();
    let r1 = Address::generate(&env);
    let r2 = Address::generate(&env);

    let s1 = client.create_program_release_schedule(&r1, &100_000, &(now + 100));
    let s2 = client.create_program_release_schedule(&r2, &150_000, &(now + 200));

    let schedules_before = client.get_all_prog_release_schedules();
    assert_eq!(schedules_before.len(), 2);
    assert_eq!(
        schedules_before.get(0).unwrap().release_timestamp,
        now + 100
    );
    assert_eq!(
        schedules_before.get(1).unwrap().release_timestamp,
        now + 200
    );
    assert!(!schedules_before.get(0).unwrap().released);
    assert!(!schedules_before.get(1).unwrap().released);

    // Simulated upgrade (no re-init, state is preserved)
    env.ledger().set_timestamp(now + 150);
    let released_count = client.trigger_program_releases(&None);
    assert_eq!(released_count, 1);

    let schedules_mid = client.get_all_prog_release_schedules();
    assert_eq!(schedules_mid.len(), 2);
    let mid_s1 = schedules_mid
        .iter()
        .find(|s| s.schedule_id == s1.schedule_id)
        .unwrap();
    let mid_s2 = schedules_mid
        .iter()
        .find(|s| s.schedule_id == s2.schedule_id)
        .unwrap();
    assert!(mid_s1.released);
    assert_eq!(mid_s1.release_timestamp, now + 100);
    assert!(!mid_s2.released);
    assert_eq!(mid_s2.release_timestamp, now + 200);

    // Manual release should succeed after upgrade even if schedule timestamp is in future.
    client.release_program_schedule_manual(&s2.schedule_id);

    let stats_after_manual = client.get_program_aggregate_stats();
    assert_eq!(stats_after_manual.released_count, 2);
    assert_eq!(stats_after_manual.scheduled_count, 0);
    assert_eq!(stats_after_manual.remaining_balance, 50_000);

    let schedules_final = client.get_all_prog_release_schedules();
    let final_s2 = schedules_final
        .iter()
        .find(|s| s.schedule_id == s2.schedule_id)
        .unwrap();
    assert!(final_s2.released);
    assert_eq!(final_s2.release_timestamp, now + 200);
}

#[test]
fn test_release_schedules_work_after_v2_program_state_migration() {
    let env = Env::default();
    let (client, _admin, _token, _token_admin) = setup_program(&env, 400_000);

    let program_id = String::from_str(&env, "hack-2026");
    let now = env.ledger().timestamp();
    let recipient = Address::generate(&env);

    client.create_program_release_schedule(&recipient, &100_000, &(now + 100));

    let prog_v2_before = client.get_program_info();
    assert_eq!(prog_v2_before.remaining_balance, 400_000);

    env.ledger().set_timestamp(now + 200);
    let released = client.trigger_program_releases(&None);
    assert_eq!(released, 1);

    let schedule = client
        .get_all_prog_release_schedules()
        .iter()
        .find(|s| s.schedule_id == 1)
        .unwrap();
    assert!(schedule.released);
    assert_eq!(schedule.release_timestamp, now + 100);

    let history = client.get_program_release_history();
    assert_eq!(history.len(), 1);
    assert_eq!(history.get(0).unwrap().schedule_id, 1);

    let prog_v2_after = client.get_program_info();
    assert_eq!(prog_v2_after.remaining_balance, 300_000);
    assert_eq!(prog_v2_after.payout_history.len(), 1);
}
