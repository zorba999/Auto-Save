//! Auto-Save Pot: crate root.
//!
//! Structure:
//!   - `money`    : money helpers (cents, round-up, bps)
//!   - `runtime`  : the traits (Rialo primitives: ledger, api, clock, notifier)
//!   - `contract` : the pot logic (portable to Rialo)
//!   - `vault`    : multi-pot manager
//!   - `sim`      : local simulator (mocks) so we can test with no network

pub mod contract;
pub mod money;
pub mod runtime;
pub mod sim;
pub mod vault;
