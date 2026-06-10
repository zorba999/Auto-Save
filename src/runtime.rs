//! Runtime abstraction: the layer that decouples the contract logic from the
//! platform it runs on.
//!
//! These traits map directly to the primitives Rialo provides natively:
//!   - `Ledger`    -> move funds (deposit/withdraw/balance)
//!   - `ApiClient` -> native API call (Rialo: call a web API from inside the contract)
//!   - `Clock`     -> time / date (Rialo: native timers)
//!   - `Notifier`  -> notify the user
//!
//! The local simulator (sim.rs) implements these traits with mocks so we can
//! test locally. When Rialo access is ready, we implement them with the real
//! Rialo SDK. The contract (contract.rs) never knows which one is used, so it
//! stays portable.

use crate::money::Cents;

/// A date as a "day" number (day index since epoch). Kept simple so the
/// simulator is deterministic.
pub type DayIndex = u64;

/// A wallet address (kept as a String for the demo).
pub type Address = String;

/// Errors that can occur in the runtime.
#[derive(Debug, PartialEq, Eq)]
pub enum RuntimeError {
    InsufficientFunds,
    ApiUnavailable,
    NotAuthorized,
}

/// Ledger: moves funds around. Rialo: native token movement inside the protocol.
pub trait Ledger {
    /// Pull `amount` from the `from` wallet into the pot (contract).
    fn pull(&mut self, from: &Address, amount: Cents) -> Result<(), RuntimeError>;
    /// Push `amount` from the pot to the `to` wallet.
    fn push(&mut self, to: &Address, amount: Cents) -> Result<(), RuntimeError>;
    /// Balance of a wallet.
    fn balance_of(&self, who: &Address) -> Cents;
}

/// ApiClient: a native web API call. This is the big Rialo feature: the
/// contract can call an API directly, with no oracle and no middleware.
pub trait ApiClient {
    /// Ask the calendar API: is `day` a workday?
    fn is_workday(&self, day: DayIndex) -> Result<bool, RuntimeError>;
}

/// Clock: the current time. Rialo: native timers (daily/weekly).
pub trait Clock {
    fn today(&self) -> DayIndex;
}

/// Notifier: notify the user (push notification).
pub trait Notifier {
    fn notify(&mut self, to: &Address, msg: &str);
}

/// Bundle of every capability the contract needs. The contract takes a
/// `&mut Env`, so it does not know whether it is the sim or real Rialo.
pub struct Env<'a> {
    pub ledger: &'a mut dyn Ledger,
    pub api: &'a dyn ApiClient,
    pub clock: &'a dyn Clock,
    pub notifier: &'a mut dyn Notifier,
}
