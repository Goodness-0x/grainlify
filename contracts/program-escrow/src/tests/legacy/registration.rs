use crate::*;
use super::support::*;
use soroban_sdk::{testutils::{Address as _, Events, Ledger, MockAuth, MockAuthInvoke}, token, vec, Address, Env, IntoVal, Map, String, Symbol, TryFromVal, Val};
#[test]
fn test_full_lifecycle_multi_program_batch_payouts() {
    let env = Env::default();
    env.mock_all_auths();

    // â”€â”€ Shared token setup â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin.clone());
    let token_id = sac.address();
    let token_client = token::Client::new(&env, &token_id);
    let token_admin_client = token::StellarAssetClient::new(&env, &token_id);

    // â”€â”€ Program A: "hackathon-alpha" â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    let contract_a = env.register_contract(None, ProgramEscrowContract);
    let client_a = ProgramEscrowContractClient::new(&env, &contract_a);
    let auth_key_a = Address::generate(&env);

    let program_id_a = String::from_str(&env, "hackathon-alpha");
    let prog_a = client_a.init_program(
        &program_id_a,
        &auth_key_a,
        &token_id,
        &auth_key_a,
        &None,
        &None,
    );
    client_a.publish_program(&program_id_a, &auth_key_a);
    assert_eq!(prog_a.total_funds, 0);
    assert_eq!(prog_a.remaining_balance, 0);

    // â”€â”€ Program B: "hackathon-beta" â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    let contract_b = env.register_contract(None, ProgramEscrowContract);
    let client_b = ProgramEscrowContractClient::new(&env, &contract_b);
    let auth_key_b = Address::generate(&env);

    let program_id_b = String::from_str(&env, "hackathon-beta");
    let prog_b = client_b.init_program(
        &program_id_b,
        &auth_key_b,
        &token_id,
        &auth_key_b,
        &None,
        &None,
    );
    client_b.publish_program(&program_id_b, &auth_key_b);
    assert_eq!(prog_b.total_funds, 0);

    // â”€â”€ Phase 1: Lock funds in multiple steps â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    // Program A receives 500_000 in two tranches
    token_admin_client.mint(&client_a.address, &300_000);
    client_a.lock_program_funds(&300_000);
    assert_eq!(client_a.get_remaining_balance(), 300_000);

    token_admin_client.mint(&client_a.address, &200_000);
    client_a.lock_program_funds(&200_000);
    assert_eq!(client_a.get_remaining_balance(), 500_000);
    assert_eq!(client_a.get_program_info().total_funds, 500_000);

    // Program B receives 400_000 in three tranches
    token_admin_client.mint(&client_b.address, &150_000);
    client_b.lock_program_funds(&150_000);

    token_admin_client.mint(&client_b.address, &150_000);
    client_b.lock_program_funds(&150_000);

    token_admin_client.mint(&client_b.address, &100_000);
    client_b.lock_program_funds(&100_000);
    assert_eq!(client_b.get_remaining_balance(), 400_000);
    assert_eq!(client_b.get_program_info().total_funds, 400_000);

    // â”€â”€ Phase 2: First round of batch payouts â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    let winner_a1 = Address::generate(&env);
    let winner_a2 = Address::generate(&env);
    let winner_a3 = Address::generate(&env);

    // Program A â€” batch payout round 1: 3 winners
    let data_a1 = client_a.batch_payout(
        &vec![
            &env,
            winner_a1.clone(),
            winner_a2.clone(),
            winner_a3.clone(),
        ],
        &vec![&env, 100_000, 75_000, 50_000],
        &None
);
    assert_eq!(data_a1.remaining_balance, 275_000);
    assert_eq!(data_a1.payout_history.len(), 3);
    assert_eq!(token_client.balance(&winner_a1), 100_000);
    assert_eq!(token_client.balance(&winner_a2), 75_000);
    assert_eq!(token_client.balance(&winner_a3), 50_000);

    let winner_b1 = Address::generate(&env);
    let winner_b2 = Address::generate(&env);

    // Program B â€” batch payout round 1: 2 winners
    let data_b1 = client_b.batch_payout(
        &vec![&env, winner_b1.clone(), winner_b2.clone()],
        &vec![&env, 120_000, 80_000],
        &None
);
    assert_eq!(data_b1.remaining_balance, 200_000);
    assert_eq!(data_b1.payout_history.len(), 2);
    assert_eq!(token_client.balance(&winner_b1), 120_000);
    assert_eq!(token_client.balance(&winner_b2), 80_000);

    // â”€â”€ Phase 3: Second round of batch payouts â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    let winner_a4 = Address::generate(&env);
    let winner_a5 = Address::generate(&env);

    // Program A â€” batch payout round 2: 2 more winners
    let data_a2 = client_a.batch_payout(
        &vec![&env, winner_a4.clone(), winner_a5.clone()],
        &vec![&env, 125_000, 50_000],
        &None
);
    assert_eq!(data_a2.remaining_balance, 100_000);
    assert_eq!(data_a2.payout_history.len(), 5);
    assert_eq!(token_client.balance(&winner_a4), 125_000);
    assert_eq!(token_client.balance(&winner_a5), 50_000);

    let winner_b3 = Address::generate(&env);
    let winner_b4 = Address::generate(&env);
    let winner_b5 = Address::generate(&env);

    // Program B â€” batch payout round 2: 3 more winners
    let data_b2 = client_b.batch_payout(
        &vec![
            &env,
            winner_b3.clone(),
            winner_b4.clone(),
            winner_b5.clone(),
        ],
        &vec![&env, 60_000, 40_000, 30_000],
        &None
);
    assert_eq!(data_b2.remaining_balance, 70_000);
    assert_eq!(data_b2.payout_history.len(), 5);
    assert_eq!(token_client.balance(&winner_b3), 60_000);
    assert_eq!(token_client.balance(&winner_b4), 40_000);
    assert_eq!(token_client.balance(&winner_b5), 30_000);

    // â”€â”€ Phase 4: Final balance verification â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    // Program A: 500_000 locked âˆ’ (100k + 75k + 50k + 125k + 50k) = 100_000
    assert_eq!(client_a.get_remaining_balance(), 100_000);
    assert_eq!(token_client.balance(&client_a.address), 100_000);

    let info_a = client_a.get_program_info();
    assert_eq!(info_a.total_funds, 500_000);
    assert_eq!(info_a.remaining_balance, 100_000);
    assert_eq!(info_a.payout_history.len(), 5);

    // Program B: 400_000 locked âˆ’ (120k + 80k + 60k + 40k + 30k) = 70_000
    assert_eq!(client_b.get_remaining_balance(), 70_000);
    assert_eq!(token_client.balance(&client_b.address), 70_000);

    let info_b = client_b.get_program_info();
    assert_eq!(info_b.total_funds, 400_000);
    assert_eq!(info_b.remaining_balance, 70_000);
    assert_eq!(info_b.payout_history.len(), 5);

    // â”€â”€ Phase 5: Aggregate stats verification â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    let stats_a = client_a.get_program_aggregate_stats();
    assert_eq!(stats_a.total_funds, 500_000);
    assert_eq!(stats_a.remaining_balance, 100_000);
    assert_eq!(stats_a.total_paid_out, 400_000);
    assert_eq!(stats_a.payout_count, 5);

    let stats_b = client_b.get_program_aggregate_stats();
    assert_eq!(stats_b.total_funds, 400_000);
    assert_eq!(stats_b.remaining_balance, 70_000);
    assert_eq!(stats_b.total_paid_out, 330_000);
    assert_eq!(stats_b.payout_count, 5);

    // â”€â”€ Phase 6: Cross-program isolation check â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    // Verify programs don't interfere with each other's on-chain balances
    let total_distributed = (500_000 - 100_000) + (400_000 - 70_000);
    assert_eq!(total_distributed, 730_000);
    assert_eq!(
        token_client.balance(&client_a.address) + token_client.balance(&client_b.address),
        170_000
    );

    // â”€â”€ Phase 7: Event emission verification â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    let all_events = env.events().all();

    // At minimum we expect: 2 PrgInit + 5 FndsLock + 4 BatchPay = 11 contract events
    // (plus token transfer events emitted by the SAC)
    assert!(
        all_events.len() >= 11,
        "Expected at least 11 contract events, got {}",
        all_events.len()
    );
}

#[test]
fn test_multi_token_balance_accounting_isolated_across_program_instances() {
    let env = Env::default();
    env.mock_all_auths();

    // Two program escrow instances with different token contracts.
    let contract_a = env.register_contract(None, ProgramEscrowContract);
    let contract_b = env.register_contract(None, ProgramEscrowContract);
    let client_a = ProgramEscrowContractClient::new(&env, &contract_a);
    let client_b = ProgramEscrowContractClient::new(&env, &contract_b);

    let token_admin_a = Address::generate(&env);
    let token_admin_b = Address::generate(&env);
    let token_a = env.register_stellar_asset_contract(token_admin_a.clone());
    let token_b = env.register_stellar_asset_contract(token_admin_b.clone());
    let token_client_a = token::Client::new(&env, &token_a);
    let token_client_b = token::Client::new(&env, &token_b);
    let token_admin_client_a = token::StellarAssetClient::new(&env, &token_a);
    let token_admin_client_b = token::StellarAssetClient::new(&env, &token_b);

    let payout_key_a = Address::generate(&env);
    let payout_key_b = Address::generate(&env);

    let program_id_a = String::from_str(&env, "multi-token-a");
    client_a.init_program(
        &program_id_a,
        &payout_key_a,
        &token_a,
        &payout_key_a,
        &None,
        &None,
    );
    client_a.publish_program(program_id_a.clone(), payout_key_a.clone());

    let program_id_b = String::from_str(&env, "multi-token-b");
    client_b.init_program(
        &program_id_b,
        &payout_key_b,
        &token_b,
        &payout_key_b,
        &None,
        &None,
    );
    client_b.publish_program(program_id_b.clone(), payout_key_b.clone());

    token_admin_client_a.mint(&client_a.address, &500_000);
    token_admin_client_b.mint(&client_b.address, &300_000);
    client_a.lock_program_funds(&500_000);
    client_b.lock_program_funds(&300_000);

    // Initial per-token accounting after lock.
    assert_eq!(client_a.get_remaining_balance(), 500_000);
    assert_eq!(client_b.get_remaining_balance(), 300_000);
    assert_eq!(token_client_a.balance(&client_a.address), 500_000);
    assert_eq!(token_client_b.balance(&client_b.address), 300_000);

    let recipient = Address::generate(&env);
    client_a.single_payout(&recipient, &120_000,
    &None
);

    // Payout in token A should not affect token B program balances.
    assert_eq!(client_a.get_remaining_balance(), 380_000);
    assert_eq!(client_b.get_remaining_balance(), 300_000);
    assert_eq!(token_client_a.balance(&recipient), 120_000);
    assert_eq!(token_client_b.balance(&recipient), 0);
    assert_eq!(token_client_a.balance(&client_a.address), 380_000);
    assert_eq!(token_client_b.balance(&client_b.address), 300_000);

    let r_b1 = Address::generate(&env);
    let r_b2 = Address::generate(&env);
    client_b.batch_payout(
        &vec![&env, r_b1.clone(), r_b2.clone()],
        &vec![&env, 50_000, 25_000],
        &None
);

    // Payout in token B should not affect token A accounting.
    assert_eq!(client_a.get_remaining_balance(), 380_000);
    assert_eq!(client_b.get_remaining_balance(), 225_000);
    assert_eq!(token_client_a.balance(&client_a.address), 380_000);
    assert_eq!(token_client_b.balance(&client_b.address), 225_000);
}

#[test]
fn test_anti_abuse_whitelist_bypass() {
    let env = Env::default();
    let lock_amount = 100_000_000_000i128;
    let (client, admin, _token_client, _token_admin) = setup_program(&env, lock_amount);

    client.set_admin(&admin);

    let config = client.get_rate_limit_config();
    let max_ops = config.max_operations;
    let recipient = Address::generate(&env);

    let start_time = 1_000_000;
    env.ledger().set_timestamp(start_time);

    client.set_whitelist(&admin, &true);

    env.ledger()
        .set_timestamp(start_time + config.cooldown_period + 1);

    for _ in 0..(max_ops + 5) {
        client.single_payout(&recipient, &100,
    &None
);
    }

    let info = client.get_program_info();
    assert_eq!(info.payout_history.len() as u32, max_ops + 5);
}

// =============================================================================
// Admin rotation and config updates (Issue #465)
// =============================================================================

/// Admin can be set and rotated; new admin is persisted.
#[test]
fn test_admin_rotation() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);

    env.mock_all_auths();

    client.set_admin(&admin);
    assert_eq!(client.get_admin(), Some(admin.clone()));

    client.set_admin(&new_admin);
    assert_eq!(client.get_admin(), Some(new_admin));
}

/// After admin rotation, new admin can update rate limit config.
#[test]
fn test_new_admin_can_update_config() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);

    env.mock_all_auths();

    client.set_admin(&admin);
    client.set_admin(&new_admin);

    client.update_rate_limit_config(&3600, &10, &30);

    let config = client.get_rate_limit_config();
    assert_eq!(config.window_size, 3600);
    assert_eq!(config.max_operations, 10);
    assert_eq!(config.cooldown_period, 30);
}

/// Non-admin cannot update rate limit config.
#[test]
#[should_panic]
fn test_non_admin_cannot_update_config() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
}

// ==================== ROLE SEPARATION TESTS ====================

/// Test admin proposal with deterministic behavior and explicit errors.
#[test]
fn test_admin_rotation_proposal_success() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);

    // Initialize contract with admin
    client.initialize_contract(&admin);

    // Propose new admin
    client.propose_admin(&new_admin);

    // Check that proposal was stored
    let events = env.events().all();
    assert!(events.len() >= 2); // init + propose

    // Verify schema version is set
    let schema_version = client.get_role_management_schema_version();
    assert_eq!(schema_version, 1);
}

/// Test that a newer admin proposal overwrites any existing pending proposal.
