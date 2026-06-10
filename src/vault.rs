//! Vault: a multi-pot manager. One user, many pots (different goals):
//! "car", "vacation", "emergency fund"... each with its own rules and goal.
//!
//! Events and the timer are dispatched to every pot.
//! In Rialo: this can be a map inside the contract state.

use std::collections::HashMap;

use crate::contract::{PaymentEvent, SavingsPot};
use crate::money::Cents;
use crate::runtime::{Env, RuntimeError};

/// How many days between interest accruals (a month == 30 days).
const INTEREST_PERIOD_DAYS: u64 = 30;

#[derive(Default)]
pub struct Vault {
    pub pots: HashMap<String, SavingsPot>,
    /// Last day interest was accrued (so we do not accrue twice).
    last_interest_day: u64,
}

impl Vault {
    pub fn new() -> Self {
        Vault::default()
    }

    /// Add a new pot under a name.
    pub fn add_pot(&mut self, name: &str, pot: SavingsPot) {
        self.pots.insert(name.to_string(), pot);
    }

    pub fn get(&self, name: &str) -> Option<&SavingsPot> {
        self.pots.get(name)
    }

    /// EVENT: dispatch the payment to every pot (each applies its own rules).
    /// Returns the total amount added across all pots.
    pub fn on_payment_event(
        &mut self,
        env: &mut Env,
        ev: &PaymentEvent,
    ) -> Result<Cents, RuntimeError> {
        let mut total = 0;
        for pot in self.pots.values_mut() {
            total += pot.on_payment_event(env, ev)?.added;
        }
        Ok(total)
    }

    /// TIMER: every day. Triggers each pot's daily save, and interest every 30 days.
    pub fn on_daily_timer(&mut self, env: &mut Env) -> Result<Cents, RuntimeError> {
        let today = env.clock.today();
        let mut total = 0;

        for pot in self.pots.values_mut() {
            total += pot.on_daily_timer(env)?.added;
        }

        // Interest: every 30 days.
        if today >= self.last_interest_day + INTEREST_PERIOD_DAYS {
            self.last_interest_day = today;
            for pot in self.pots.values_mut() {
                total += pot.accrue_interest(env)?;
            }
        }
        Ok(total)
    }

    /// Withdraw from a specific pot.
    pub fn withdraw(&mut self, env: &mut Env, name: &str) -> Result<Cents, RuntimeError> {
        match self.pots.get_mut(name) {
            Some(pot) => pot.try_withdraw(env),
            None => Err(RuntimeError::NotAuthorized),
        }
    }

    /// Total funds across all pots.
    pub fn total_saved(&self) -> Cents {
        self.pots.values().map(|p| p.balance).sum()
    }
}
