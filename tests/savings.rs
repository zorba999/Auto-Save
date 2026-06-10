//! Integration tests: exercise the contract logic on the simulator.
//! `cargo test`

use auto_save_pot::contract::{PaymentEvent, Rule, SavingsPot};
use auto_save_pot::runtime::{Env, Ledger};
use auto_save_pot::sim::{LogNotifier, MemLedger, MockCalendar, SimClock};

const USD: u64 = 100;

/// Helper: builds a full setup and hands out the pieces.
struct Harness {
    ledger: MemLedger,
    calendar: MockCalendar,
    clock: SimClock,
    notifier: LogNotifier,
}

impl Harness {
    fn new(start_day: u64, user_funds: u64) -> Self {
        let mut ledger = MemLedger::new();
        ledger.fund("u", user_funds);
        Harness {
            ledger,
            calendar: MockCalendar::new(),
            clock: SimClock::new(start_day),
            notifier: LogNotifier::new(),
        }
    }
    fn env(&mut self) -> Env {
        Env {
            ledger: &mut self.ledger,
            api: &self.calendar,
            clock: &self.clock,
            notifier: &mut self.notifier,
        }
    }
}

#[test]
fn round_up_adds_remainder() {
    let mut h = Harness::new(0, 10_000 * USD);
    let mut pot = SavingsPot::new("u", 1000 * USD, vec![Rule::RoundUp]);

    // purchase of 12.50 -> round-up 0.50
    let o = pot
        .on_payment_event(&mut h.env(), &PaymentEvent { category: "x".into(), amount: 1250 })
        .unwrap();
    assert_eq!(o.added, 50);
    assert_eq!(pot.balance, 50);

    // purchase of 100.00 -> round-up 0
    let o = pot
        .on_payment_event(&mut h.env(), &PaymentEvent { category: "x".into(), amount: 10_000 })
        .unwrap();
    assert_eq!(o.added, 0);
    assert_eq!(pot.balance, 50);
}

#[test]
fn per_category_and_percentage() {
    let mut h = Harness::new(0, 10_000 * USD);
    let mut pot = SavingsPot::new(
        "u",
        1000 * USD,
        vec![
            Rule::PerCategory { category: "coffee".into(), amount: 5 * USD },
            Rule::Percentage { category: "salary".into(), bps: 1000 }, // 10%
        ],
    );

    // coffee -> fixed $5 (round-up is not enabled here)
    let o = pot
        .on_payment_event(&mut h.env(), &PaymentEvent { category: "coffee".into(), amount: 1250 })
        .unwrap();
    assert_eq!(o.added, 5 * USD);

    // salary 1000 USD -> 10% = 100 USD
    let o = pot
        .on_payment_event(&mut h.env(), &PaymentEvent { category: "salary".into(), amount: 1000 * USD })
        .unwrap();
    assert_eq!(o.added, 100 * USD);
    assert_eq!(pot.balance, 105 * USD);
}

#[test]
fn daily_timer_workday_vs_weekend() {
    let mut h = Harness::new(0, 10_000 * USD);
    let mut pot = SavingsPot::new("u", 1000 * USD, vec![Rule::DailyWorkday { amount: 20 * USD }]);

    // day 0 = Monday (workday) -> 20 USD
    h.clock.set(0);
    let o = pot.on_daily_timer(&mut h.env()).unwrap();
    assert_eq!(o.added, 20 * USD);

    // day 5 = Saturday (weekend) -> 0
    h.clock.set(5);
    let o = pot.on_daily_timer(&mut h.env()).unwrap();
    assert_eq!(o.added, 0);
}

#[test]
fn goal_reached_unlocks_and_notifies() {
    let mut h = Harness::new(0, 10_000 * USD);
    let mut pot = SavingsPot::new("u", 50 * USD, vec![Rule::PerCategory { category: "x".into(), amount: 50 * USD }]);
    assert!(pot.locked);

    let o = pot
        .on_payment_event(&mut h.env(), &PaymentEvent { category: "x".into(), amount: 1 })
        .unwrap();
    assert!(o.goal_reached_now);
    assert!(!pot.locked);
    // notification recorded
    assert!(h.notifier.messages.iter().any(|(to, m)| to == "u" && m.contains("Goal reached")));
}

#[test]
fn withdraw_after_goal_no_penalty() {
    let mut h = Harness::new(0, 10_000 * USD);
    let mut pot = SavingsPot::new("u", 50 * USD, vec![Rule::PerCategory { category: "x".into(), amount: 60 * USD }]);
    pot.on_payment_event(&mut h.env(), &PaymentEvent { category: "x".into(), amount: 1 }).unwrap();
    assert!(!pot.locked);

    let before = h.ledger.balance_of(&"u".to_string());
    let got = pot.try_withdraw(&mut h.env()).unwrap();
    assert_eq!(got, 60 * USD);
    assert_eq!(pot.balance, 0);
    // returned in full (it pulled 60, returns 60)
    assert_eq!(h.ledger.balance_of(&"u".to_string()), before + 60 * USD);
}

#[test]
fn early_withdraw_with_10pct_penalty() {
    let mut h = Harness::new(0, 10_000 * USD);
    // large goal, so the user withdraws early
    let mut pot = SavingsPot::new("u", 1000 * USD, vec![Rule::PerCategory { category: "x".into(), amount: 100 * USD }]);
    pot.on_payment_event(&mut h.env(), &PaymentEvent { category: "x".into(), amount: 1 }).unwrap();
    assert!(pot.locked);
    assert_eq!(pot.balance, 100 * USD);

    let got = pot.try_withdraw(&mut h.env()).unwrap();
    // penalty 10% = 10 USD -> user gets 90 USD
    assert_eq!(got, 90 * USD);
    // penalty went to charity_pool
    assert_eq!(h.ledger.balance_of(&"charity_pool".to_string()), 10 * USD);
}

#[test]
fn interest_accrues_on_balance() {
    let mut h = Harness::new(0, 10_000 * USD);
    h.ledger.fund("yield_source", 10_000 * USD);
    let mut pot = SavingsPot::new("u", 10_000 * USD, vec![Rule::PerCategory { category: "x".into(), amount: 1000 * USD }])
        .with_interest(100); // 1%
    pot.on_payment_event(&mut h.env(), &PaymentEvent { category: "x".into(), amount: 1 }).unwrap();
    assert_eq!(pot.balance, 1000 * USD);
    // 1% of 1000 USD = 10 USD
    let added = pot.accrue_interest(&mut h.env()).unwrap();
    assert_eq!(added, 10 * USD);
    assert_eq!(pot.balance, 1010 * USD);
}

#[test]
fn emergency_skips_penalty() {
    let mut h = Harness::new(0, 10_000 * USD);
    let mut pot = SavingsPot::new("u", 1000 * USD, vec![Rule::PerCategory { category: "x".into(), amount: 100 * USD }]);
    pot.on_payment_event(&mut h.env(), &PaymentEvent { category: "x".into(), amount: 1 }).unwrap();
    assert!(pot.locked);
    pot.declare_emergency();
    let got = pot.try_withdraw(&mut h.env()).unwrap();
    // no penalty: full 100 USD
    assert_eq!(got, 100 * USD);
    assert_eq!(h.ledger.balance_of(&"charity_pool".to_string()), 0);
}

#[test]
fn vault_dispatches_event_to_pots() {
    use auto_save_pot::vault::Vault;
    let mut h = Harness::new(0, 10_000 * USD);
    let mut vault = Vault::new();
    vault.add_pot("a", SavingsPot::new("u", 1000 * USD, vec![Rule::RoundUp]));
    vault.add_pot("b", SavingsPot::new("u", 1000 * USD, vec![Rule::PerCategory { category: "coffee".into(), amount: 5 * USD }]));
    // coffee purchase 12.50 -> pot a: round-up 0.50, pot b: 5 USD
    let total = vault.on_payment_event(&mut h.env(), &PaymentEvent { category: "coffee".into(), amount: 1250 }).unwrap();
    assert_eq!(total, 50 + 500);
    assert_eq!(vault.get("a").unwrap().balance, 50);
    assert_eq!(vault.get("b").unwrap().balance, 500);
    assert_eq!(vault.total_saved(), 550);
}

#[test]
fn insufficient_funds_returns_error() {
    let mut h = Harness::new(0, 10 * USD); // only 10 USD in wallet
    let mut pot = SavingsPot::new("u", 1000 * USD, vec![Rule::PerCategory { category: "x".into(), amount: 50 * USD }]);
    let r = pot.on_payment_event(&mut h.env(), &PaymentEvent { category: "x".into(), amount: 1 });
    assert!(r.is_err());
}
