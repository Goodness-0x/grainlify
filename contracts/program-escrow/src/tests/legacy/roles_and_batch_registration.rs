use crate::*;
use super::support::*;
use soroban_sdk::{testutils::{Address as _, Events, Ledger, MockAuth, MockAuthInvoke}, token, vec, Address, Env, IntoVal, Map, String, Symbol, TryFromVal, Val};
#[test]
fn test_admin_rotation_latest_proposal_overwrites_previous() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let new_admin1 = Address::generate(&env);
    let new_admin2 = Address::generate(&env);

    // Initialize contract with admin
    client.initialize_contract(&admin);

    // Propose first admin, then replace it with a second proposal.
    client.propose_admin(&new_admin1);
    client.propose_admin(&new_admin2);

    // The pending proposal should now point at the newer candidate.
    let pending_admin: Address = env.as_contract(&contract_id, || {
        env.storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .unwrap()
    });
    assert_eq!(pending_admin, new_admin2);
}

/// Test admin rotation acceptance success.
#[test]
fn test_admin_rotation_acceptance_success() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);

    // Initialize contract with admin
    client.initialize_contract(&admin);

    // Propose new admin at timestamp T
    env.ledger().with_mut(|li| li.timestamp = 1_000_000);
    client.propose_admin(&new_admin);

    // Advance time past the 24h timelock before accepting
    env.ledger().with_mut(|li| li.timestamp = 1_000_000 + ROTATION_TIMELOCK_DELAY);

    // Accept admin role
    client.accept_admin();

    // Verify admin was updated
    let current_admin = client.get_admin().unwrap();
    assert_eq!(current_admin, new_admin);

    // Check events
    let events = env.events().all();
    assert!(events.len() >= 3); // init + propose + accept
}

/// Test admin rotation acceptance without proposal.
#[test]
#[should_panic(expected = "No admin rotation in progress")]
fn test_admin_acceptance_without_proposal() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);

    // Initialize contract with admin
    client.initialize_contract(&admin);

    // Try to accept without proposal - should fail
    client.accept_admin();
}

/// Test admin rotation cancellation success.
#[test]
fn test_admin_rotation_cancellation_success() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);

    // Initialize contract with admin
    client.initialize_contract(&admin);

    // Propose new admin
    client.propose_admin(&new_admin);

    // Cancel admin rotation
    client.cancel_admin_rotation();

    // Verify original admin is still in place
    let current_admin = client.get_admin().unwrap();
    assert_eq!(current_admin, admin);
}

/// Test controller rotation proposal with deterministic behavior.
#[test]
fn test_controller_rotation_proposal_success() {
    let env = Env::default();
    let (client, admin, _token, _token_admin) = setup_program(&env, 0);

    let new_controller = Address::generate(&env);
    let program_id = String::from_str(&env, "hack-2026");

    // Propose new controller
    client.propose_controller(&program_id, &admin, &new_controller);

    // Check that proposal was stored
    let events = env.events().all();
    assert!(events.len() >= 3); // init + publish + propose

    // Verify schema version is set
    let schema_version = client.get_role_management_schema_version();
    assert_eq!(schema_version, 1);
}

/// Test controller rotation already in progress error.
#[test]
#[should_panic(expected = "Controller rotation already in progress")]
fn test_controller_rotation_already_in_progress() {
    let env = Env::default();
    let (client, admin, _token, _token_admin) = setup_program(&env, 0);

    let new_controller1 = Address::generate(&env);
    let new_controller2 = Address::generate(&env);
    let program_id = String::from_str(&env, "hack-2026");

    // Propose first controller
    client.propose_controller(&program_id, &admin, &new_controller1);

    // Try to propose second controller - should fail
    client.propose_controller(&program_id, &admin, &new_controller2);
}

/// Test controller rotation acceptance success.
#[test]
fn test_controller_rotation_acceptance_success() {
    let env = Env::default();
    let (client, admin, _token, _token_admin) = setup_program(&env, 0);

    let new_controller = Address::generate(&env);
    let program_id = String::from_str(&env, "hack-2026");

    // Propose new controller at timestamp T
    env.ledger().with_mut(|li| li.timestamp = 1_000_000);
    client.propose_controller(&program_id, &admin, &new_controller);

    // Advance time past the 24h timelock before accepting
    env.ledger().with_mut(|li| li.timestamp = 1_000_000 + ROTATION_TIMELOCK_DELAY);

    // Accept controller role
    client.accept_controller(&program_id);

    // Verify controller was updated
    let program_info = client.get_program_info();
    assert_eq!(program_info.authorized_payout_key, new_controller);

    // Check events
    let events = env.events().all();
    assert!(events.len() >= 4); // init + publish + propose + accept
}

/// Test controller rotation cancellation success.
#[test]
fn test_controller_rotation_cancellation_success() {
    let env = Env::default();
    let (client, admin, _token, _token_admin) = setup_program(&env, 0);

    let new_controller = Address::generate(&env);
    let program_id = String::from_str(&env, "hack-2026");
    let original_controller = client.get_program_info().authorized_payout_key;

    // Propose new controller
    client.propose_controller(&program_id, &admin, &new_controller);

    // Cancel controller rotation
    client.cancel_controller_rotation(&program_id, &admin);

    // Verify original controller is still in place
    let program_info = client.get_program_info();
    assert_eq!(program_info.authorized_payout_key, original_controller);
}

/// Test role rotation blocked during emergency mode.
#[test]
#[should_panic(expected = "Role rotation not allowed")]
fn test_role_rotation_blocked_during_emergency() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);

    // Initialize contract with admin
    client.initialize_contract(&admin);

    // Enable read-only mode (emergency)
    client.set_read_only_mode(&true);

    // Try to propose admin - should fail
    client.propose_admin(&new_admin);
}

/// Test invalid role proposal error.
#[test]
#[should_panic(expected = "Invalid role proposal")]
fn test_invalid_role_proposal() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);

    // Initialize contract with admin
    client.initialize_contract(&admin);

    // Try to propose same admin - should fail
    client.propose_admin(&admin);
}

/// Non-admins cannot update the global rate-limit configuration.
#[test]
#[should_panic(expected = "Unauthorized")]
fn test_non_admin_cannot_update_rate_limit_config() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let non_admin = Address::generate(&env);

    env.mock_all_auths();
    client.set_admin(&admin);

    // Mock only non_admin so that update_rate_limit_config sees non_admin as caller;
    // contract requires admin.require_auth(), so this must panic.
    env.mock_auths(&[MockAuth {
        address: &non_admin,
        invoke: &MockAuthInvoke {
            contract: &contract_id,
            fn_name: "update_rate_limit_config",
            args: (3600u64, 10u32, 30u64).into_val(&env),
            sub_invokes: &[],
        },
    }]);

    client.update_rate_limit_config(&3600, &10, &30);
}

// =============================================================================
// TESTS FOR batch_initialize_programs
// =============================================================================

#[test]
fn test_batch_initialize_programs_success() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);
    let mut items = Vec::new(&env);
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "prog-1"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "prog-2"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    let count = client
        .try_batch_initialize_programs(&items)
        .unwrap()
        .unwrap();
    assert_eq!(count, 2);
    assert!(client.program_exists());
}

#[test]
fn test_batch_initialize_programs_empty_err() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let items: Vec<ProgramInitItem> = Vec::new(&env);
    let res = client.try_batch_initialize_programs(&items);
    assert!(matches!(res, Err(Ok(BatchError::InvalidBatchSizeProgram))));
}

#[test]
fn test_batch_initialize_programs_duplicate_id_err() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);
    let pid = String::from_str(&env, "same-id");
    let mut items = Vec::new(&env);
    items.push_back(ProgramInitItem {
        program_id: pid.clone(),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: pid,
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    let res = client.try_batch_initialize_programs(&items);
    assert!(matches!(res, Err(Ok(BatchError::DuplicateProgramId))));
}

// =============================================================================
// EXTENDED TESTS FOR batch_initialize_programs
// =============================================================================

/// Helper: build a deterministic program ID for large-batch tests.
fn make_program_id(env: &Env, index: u32) -> String {
    let mut buf = [b'p', b'-', b'0', b'0', b'0', b'0', b'0'];
    let mut n = index;
    let mut pos = 6usize;
    loop {
        buf[pos] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 || pos == 2 {
            break;
        }
        pos -= 1;
    }
    String::from_str(env, core::str::from_utf8(&buf).unwrap())
}

#[test]
fn test_batch_register_happy_path_five_programs() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let mut items = Vec::new(&env);
    for i in 0..5u32 {
        items.push_back(ProgramInitItem {
            program_id: make_program_id(&env, i),
            authorized_payout_key: admin.clone(),
            token_address: token.clone(),
            reference_hash: None,
        });
    }

    let count = client
        .try_batch_initialize_programs(&items)
        .unwrap()
        .unwrap();
    assert_eq!(count, 5);

    for i in 0..5u32 {
        assert!(client.program_exists_by_id(&make_program_id(&env, i)));
    }
}

#[test]
fn test_batch_register_single_item() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let mut items = Vec::new(&env);
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "solo-prog"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });

    let count = client
        .try_batch_initialize_programs(&items)
        .unwrap()
        .unwrap();
    assert_eq!(count, 1);
    assert!(client.program_exists_by_id(&String::from_str(&env, "solo-prog")));
}

#[test]
fn test_batch_register_exceeds_max_batch_size() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let mut items = Vec::new(&env);
    for i in 0..(MAX_BATCH_SIZE + 1) {
        items.push_back(ProgramInitItem {
            program_id: make_program_id(&env, i),
            authorized_payout_key: admin.clone(),
            token_address: token.clone(),
            reference_hash: None,
        });
    }

    let res = client.try_batch_initialize_programs(&items);
    assert!(matches!(res, Err(Ok(BatchError::InvalidBatchSizeProgram))));
}

#[test]
fn test_batch_register_at_exact_max_batch_size() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let mut items = Vec::new(&env);
    for i in 0..MAX_BATCH_SIZE {
        items.push_back(ProgramInitItem {
            program_id: make_program_id(&env, i),
            authorized_payout_key: admin.clone(),
            token_address: token.clone(),
            reference_hash: None,
        });
    }

    let count = client
        .try_batch_initialize_programs(&items)
        .unwrap()
        .unwrap();
    assert_eq!(count, MAX_BATCH_SIZE);

    // Spot-check first, middle, and last entries
    assert!(client.program_exists_by_id(&make_program_id(&env, 0)));
    assert!(client.program_exists_by_id(&make_program_id(&env, 50)));
    assert!(client.program_exists_by_id(&make_program_id(&env, MAX_BATCH_SIZE - 1)));
}

#[test]
fn test_batch_register_program_already_exists_error() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    // Register first batch
    let mut first = Vec::new(&env);
    first.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "existing"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    client
        .try_batch_initialize_programs(&first)
        .unwrap()
        .unwrap();

    // Second batch contains the same ID â€” must fail entirely
    let mut second = Vec::new(&env);
    second.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "brand-new"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    second.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "existing"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });

    let res = client.try_batch_initialize_programs(&second);
    assert!(matches!(res, Err(Ok(BatchError::ProgramAlreadyExists))));

    // "brand-new" must NOT exist â€” all-or-nothing semantics
    assert!(!client.program_exists_by_id(&String::from_str(&env, "brand-new")));
}

#[test]
fn test_batch_register_all_or_nothing_on_duplicate() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    // Batch with valid IDs plus a duplicate â€” entire batch must be rejected
    let mut items = Vec::new(&env);
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "alpha"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "beta"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "alpha"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });

    let res = client.try_batch_initialize_programs(&items);
    assert!(matches!(res, Err(Ok(BatchError::DuplicateProgramId))));

    // Neither program should exist
    assert!(!client.program_exists_by_id(&String::from_str(&env, "alpha")));
    assert!(!client.program_exists_by_id(&String::from_str(&env, "beta")));
}

#[test]
fn test_batch_register_duplicate_at_tail() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let mut items = Vec::new(&env);
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "unique-1"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "dup-tail"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "dup-tail"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });

    let res = client.try_batch_initialize_programs(&items);
    assert!(matches!(res, Err(Ok(BatchError::DuplicateProgramId))));
}

#[test]
fn test_batch_register_different_auth_keys_and_tokens() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);

    let admin_a = Address::generate(&env);
    let admin_b = Address::generate(&env);
    let token_a = Address::generate(&env);
    let token_b = Address::generate(&env);

    let mut items = Vec::new(&env);
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "prog-a"),
        authorized_payout_key: admin_a.clone(),
        token_address: token_a.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "prog-b"),
        authorized_payout_key: admin_b.clone(),
        token_address: token_b.clone(),
        reference_hash: None,
    });

    let count = client
        .try_batch_initialize_programs(&items)
        .unwrap()
        .unwrap();
    assert_eq!(count, 2);
    assert!(client.program_exists_by_id(&String::from_str(&env, "prog-a")));
    assert!(client.program_exists_by_id(&String::from_str(&env, "prog-b")));
}

#[test]
fn test_batch_register_events_emitted_per_program() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let events_before = env.events().all().len();

    let mut items = Vec::new(&env);
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "evt-1"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "evt-2"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    items.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "evt-3"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });

    client
        .try_batch_initialize_programs(&items)
        .unwrap()
        .unwrap();

    let events_after = env.events().all().len();
    let new_events = events_after - events_before;

    // At least one event per registered program
    assert!(
        new_events >= 3,
        "Expected at least 3 events for 3 programs, got {}",
        new_events
    );
}

#[test]
fn test_batch_register_sequential_batches_no_conflict() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    // First batch
    let mut batch1 = Vec::new(&env);
    batch1.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "b1-a"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    batch1.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "b1-b"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    let c1 = client
        .try_batch_initialize_programs(&batch1)
        .unwrap()
        .unwrap();
    assert_eq!(c1, 2);

    // Second batch â€” different IDs
    let mut batch2 = Vec::new(&env);
    batch2.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "b2-a"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    batch2.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "b2-b"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    let c2 = client
        .try_batch_initialize_programs(&batch2)
        .unwrap()
        .unwrap();
    assert_eq!(c2, 2);

    // All four should exist
    assert!(client.program_exists_by_id(&String::from_str(&env, "b1-a")));
    assert!(client.program_exists_by_id(&String::from_str(&env, "b1-b")));
    assert!(client.program_exists_by_id(&String::from_str(&env, "b2-a")));
    assert!(client.program_exists_by_id(&String::from_str(&env, "b2-b")));
}

#[test]
fn test_batch_register_second_batch_conflicts_with_first() {
    let env = Env::default();
    let contract_id = env.register_contract(None, ProgramEscrowContract);
    let client = ProgramEscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    // First batch succeeds
    let mut batch1 = Vec::new(&env);
    batch1.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "shared"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    client
        .try_batch_initialize_programs(&batch1)
        .unwrap()
        .unwrap();

    // Second batch reuses "shared" â€” must fail
    let mut batch2 = Vec::new(&env);
    batch2.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "fresh"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });
    batch2.push_back(ProgramInitItem {
        program_id: String::from_str(&env, "shared"),
        authorized_payout_key: admin.clone(),
        token_address: token.clone(),
        reference_hash: None,
    });

    let res = client.try_batch_initialize_programs(&batch2);
    assert!(matches!(res, Err(Ok(BatchError::ProgramAlreadyExists))));

    // "fresh" must not exist (all-or-nothing)
    assert!(!client.program_exists_by_id(&String::from_str(&env, "fresh")));
}

// =============================================================================
// TOKEN ALLOWLIST ENFORCEMENT TESTS (#1071)
// =============================================================================
