//! Auto-Save Pot: the contract logic.
//!
//! This module knows nothing about the network or the sim. It works only
//! through the `runtime` traits. That is what keeps the logic portable to
//! Rialo with no changes.
//!
//! Mapping to Rialo:
//!   - `on_payment_event`   -> Rialo `on_event(PaymentDetected {..})`  (event-driven)
//!   - `on_daily_timer`     -> Rialo `on_timer(daily_at_8am)`         (native timer)
//!   - `try_withdraw`       -> user action (a normal transaction)
//!   - `env.api.is_workday` -> Rialo native API call (no oracle)

use crate::money::{self, Bps, Cents};
use crate::runtime::{Address, DayIndex, Env, RuntimeError};

/// A payment (purchase) event that arrives at the contract.
#[derive(Debug, Clone)]
pub struct PaymentEvent {
    pub category: String, // "coffee", "salary", "grocery", ...
    pub amount: Cents,    // how much the user paid
}

/// The rules the user picks. Each one adds to the pot in a different way.
#[derive(Debug, Clone)]
pub enum Rule {
    /// Every purchase: round up to a whole dollar and save the difference.
    /// (4730 -> save 0.70)
    RoundUp,
    /// Every purchase in this `category`: save a fixed `amount`.
    PerCategory { category: String, amount: Cents },
    /// Every workday: save `amount`. (runs in on_daily_timer)
    DailyWorkday { amount: Cents },
    /// Every purchase in this `category`: save `bps` percent. (salary -> 10%)
    Percentage { category: String, bps: Bps },
}

/// Result of any operation: how much was added and what happened.
#[derive(Debug, PartialEq, Eq)]
pub struct SaveOutcome {
    pub added: Cents,
    pub goal_reached_now: bool,
}

/// The user's pot. This is the state that lives on-chain.
#[derive(Debug)]
pub struct SavingsPot {
    pub owner: Address,
    pub balance: Cents,
    pub goal: Cents,
    pub locked: bool,
    pub rules: Vec<Rule>,
    /// Penalty if the user withdraws before reaching the goal. 1000 bps = 10%.
    pub early_withdraw_penalty_bps: Bps,
    /// A deadline: once this day passes, the pot unlocks even if the goal was
    /// not reached.
    pub unlock_day: Option<DayIndex>,
    /// Where the penalty goes (charity / another wallet).
    pub penalty_sink: Address,
    /// Interest/staking rate in bps, added to the balance monthly.
    /// In Rialo: staking/yield via a native call. Default 0.
    pub interest_bps: Bps,
    /// Emergency mode: if true, withdraw has no penalty even while locked.
    pub emergency: bool,
}

impl SavingsPot {
    pub fn new(owner: &str, goal: Cents, rules: Vec<Rule>) -> Self {
        SavingsPot {
            owner: owner.to_string(),
            balance: 0,
            goal,
            locked: true,
            rules,
            early_withdraw_penalty_bps: 1000, // 10% default
            unlock_day: None,
            penalty_sink: "charity_pool".to_string(),
            interest_bps: 0,
            emergency: false,
        }
    }

    /// Set the interest rate (builder style).
    pub fn with_interest(mut self, bps: Bps) -> Self {
        self.interest_bps = bps;
        self
    }

    /// Set the deadline unlock day (builder style).
    pub fn with_deadline(mut self, day: DayIndex) -> Self {
        self.unlock_day = Some(day);
        self
    }

    /// Internal helper: add `amount` to the pot (pulls from the user's wallet).
    fn add(&mut self, env: &mut Env, amount: Cents) -> Result<SaveOutcome, RuntimeError> {
        if amount == 0 {
            return Ok(SaveOutcome { added: 0, goal_reached_now: false });
        }
        // Pull the funds from the user into the pot (native ledger move in Rialo).
        let owner = self.owner.clone();
        env.ledger.pull(&owner, amount)?;
        self.balance += amount;

        let reached = self.check_goal(env);
        Ok(SaveOutcome { added: amount, goal_reached_now: reached })
    }

    /// EVENT HANDLER: runs when a payment arrives.
    /// Rialo: `on_event(PaymentDetected { .. })`. No bot, the contract wakes up
    /// on its own.
    pub fn on_payment_event(
        &mut self,
        env: &mut Env,
        ev: &PaymentEvent,
    ) -> Result<SaveOutcome, RuntimeError> {
        let mut total: Cents = 0;
        for rule in &self.rules {
            total += match rule {
                Rule::RoundUp => money::round_up_remainder(ev.amount),
                Rule::PerCategory { category, amount } if *category == ev.category => *amount,
                Rule::Percentage { category, bps } if *category == ev.category => {
                    money::apply_bps(ev.amount, *bps)
                }
                _ => 0,
            };
        }
        self.add(env, total)
    }

    /// TIMER HANDLER: runs every day (say 8am).
    /// Rialo: `on_timer(daily_at_8am)`. The contract schedules itself, no
    /// external cron. It calls the native API to learn whether it is a workday,
    /// so no oracle is needed.
    pub fn on_daily_timer(&mut self, env: &mut Env) -> Result<SaveOutcome, RuntimeError> {
        let today = env.clock.today();
        let is_workday = env.api.is_workday(today)?; // native API call
        let mut total: Cents = 0;
        if is_workday {
            for rule in &self.rules {
                if let Rule::DailyWorkday { amount } = rule {
                    total += *amount;
                }
            }
        }
        // Deadline: if the unlock_day has passed, unlock the pot.
        if let Some(d) = self.unlock_day {
            if today >= d {
                self.locked = false;
            }
        }
        self.add(env, total)
    }

    /// INTEREST/STAKING: add interest on the balance.
    /// In Rialo: the yield comes from staking (a native call). Here it comes
    /// from the `yield_source` pool. Called monthly (the vault triggers it in
    /// on_daily_timer when day % 30 == 0).
    pub fn accrue_interest(&mut self, env: &mut Env) -> Result<Cents, RuntimeError> {
        let interest = money::apply_bps(self.balance, self.interest_bps);
        if interest == 0 {
            return Ok(0);
        }
        // The yield comes from a staking-rewards pool.
        env.ledger.pull(&"yield_source".to_string(), interest)?;
        self.balance += interest;
        let _ = self.check_goal(env); // interest might reach the goal
        Ok(interest)
    }

    /// EMERGENCY: the user declares an emergency -> withdraw with no penalty.
    pub fn declare_emergency(&mut self) {
        self.emergency = true;
    }

    /// Check whether we reached the goal. If so, unlock the pot and notify.
    fn check_goal(&mut self, env: &mut Env) -> bool {
        if self.balance >= self.goal && self.locked {
            self.locked = false;
            let owner = self.owner.clone();
            env.notifier.notify(
                &owner,
                &format!("Goal reached! Saved: {}", money::fmt(self.balance)),
            );
            return true;
        }
        false
    }

    /// USER ACTION: the user wants to withdraw the funds.
    /// If the pot is open (goal reached, deadline passed, or emergency), they
    /// take everything with no penalty. If it is still locked, a penalty
    /// applies (the incentive not to break the goal). Returns how much the user
    /// actually received.
    pub fn try_withdraw(&mut self, env: &mut Env) -> Result<Cents, RuntimeError> {
        let owner = self.owner.clone();
        // Open pot (goal/deadline) or emergency -> no penalty.
        if !self.locked || self.emergency {
            let amount = self.balance;
            env.ledger.push(&owner, amount)?;
            self.balance = 0;
            return Ok(amount);
        }

        // Early withdraw: pay the penalty.
        let penalty = money::apply_bps(self.balance, self.early_withdraw_penalty_bps);
        let to_user = self.balance - penalty;
        let sink = self.penalty_sink.clone();
        env.ledger.push(&owner, to_user)?;
        if penalty > 0 {
            env.ledger.push(&sink, penalty)?;
        }
        self.balance = 0;
        env.notifier.notify(
            &owner,
            &format!(
                "Early withdraw. Penalty: {} sent to {}",
                money::fmt(penalty),
                sink
            ),
        );
        Ok(to_user)
    }
}
