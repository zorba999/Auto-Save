//! Local simulator: implements the `runtime` traits with mocks.
//! This is what lets us test the contract right now with no network and no
//! faucet.
//!
//! When Rialo access is ready, we replace this module with the real Rialo SDK
//! (RPC, native API, real ledger). The contract does not change.

use std::cell::Cell;
use std::collections::HashMap;

use crate::money::Cents;
use crate::runtime::{Address, ApiClient, Clock, DayIndex, Ledger, Notifier, RuntimeError};

/// In-memory ledger: tracks the balance of every wallet.
#[derive(Default)]
pub struct MemLedger {
    balances: HashMap<Address, Cents>,
}

impl MemLedger {
    pub fn new() -> Self {
        MemLedger::default()
    }
    /// Give funds to a wallet (test setup: fund the user).
    pub fn fund(&mut self, who: &str, amount: Cents) {
        *self.balances.entry(who.to_string()).or_insert(0) += amount;
    }
}

impl Ledger for MemLedger {
    fn pull(&mut self, from: &Address, amount: Cents) -> Result<(), RuntimeError> {
        let bal = self.balances.entry(from.clone()).or_insert(0);
        if *bal < amount {
            return Err(RuntimeError::InsufficientFunds);
        }
        *bal -= amount;
        Ok(())
    }
    fn push(&mut self, to: &Address, amount: Cents) -> Result<(), RuntimeError> {
        *self.balances.entry(to.clone()).or_insert(0) += amount;
        Ok(())
    }
    fn balance_of(&self, who: &Address) -> Cents {
        *self.balances.get(who).unwrap_or(&0)
    }
}

/// Mock calendar API. In reality Rialo would call an official API.
/// Here: a workday is any day that is not a weekend. weekend = day % 7 in {5, 6}.
/// Holidays can also be added manually.
pub struct MockCalendar {
    holidays: Vec<DayIndex>,
}

impl MockCalendar {
    pub fn new() -> Self {
        MockCalendar { holidays: vec![] }
    }
    pub fn with_holiday(mut self, day: DayIndex) -> Self {
        self.holidays.push(day);
        self
    }
}

impl ApiClient for MockCalendar {
    fn is_workday(&self, day: DayIndex) -> Result<bool, RuntimeError> {
        if self.holidays.contains(&day) {
            return Ok(false);
        }
        let weekday = day % 7; // 0..6
        Ok(weekday != 5 && weekday != 6) // 5,6 = weekend
    }
}

/// Controllable clock: we decide what "today" is in the sim.
pub struct SimClock {
    day: Cell<DayIndex>,
}

impl SimClock {
    pub fn new(start: DayIndex) -> Self {
        SimClock { day: Cell::new(start) }
    }
    pub fn advance(&self, days: DayIndex) {
        self.day.set(self.day.get() + days);
    }
    pub fn set(&self, day: DayIndex) {
        self.day.set(day);
    }
}

impl Clock for SimClock {
    fn today(&self) -> DayIndex {
        self.day.get()
    }
}

/// Notifier that records messages so we can inspect them in tests/demo.
#[derive(Default)]
pub struct LogNotifier {
    pub messages: Vec<(Address, String)>,
}

impl LogNotifier {
    pub fn new() -> Self {
        LogNotifier::default()
    }
}

impl Notifier for LogNotifier {
    fn notify(&mut self, to: &Address, msg: &str) {
        self.messages.push((to.clone(), msg.to_string()));
    }
}
