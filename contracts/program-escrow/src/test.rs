//! Behavior-focused tests for the program escrow contract.
//!
//! Shared fixtures live in `support`; each sibling module owns one behavioral
//! area so failures are easy to triage without duplicating setup.

extern crate std;

#[path = "tests/legacy/support.rs"]
mod support;

#[path = "tests/legacy/core_lifecycle.rs"]
mod core_lifecycle;
#[path = "tests/legacy/registration.rs"]
mod registration;
#[path = "tests/legacy/roles_and_batch_registration.rs"]
mod roles_and_batch_registration;
#[path = "tests/legacy/allowlist_and_limits.rs"]
mod allowlist_and_limits;
#[path = "tests/legacy/analytics.rs"]
mod analytics;
#[path = "tests/legacy/payouts_queries_schedules.rs"]
mod payouts_queries_schedules;
#[path = "tests/legacy/fees_and_idempotency.rs"]
mod fees_and_idempotency;
#[path = "tests/legacy/spending_limits.rs"]
mod spending_limits;
#[path = "tests/legacy/pause.rs"]
mod pause;
#[path = "tests/legacy/idempotency_regressions.rs"]
mod idempotency_regressions;
#[path = "tests/legacy/atomicity_and_admin.rs"]
mod atomicity_and_admin;