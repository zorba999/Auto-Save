//! Runnable demo: `cargo run --bin demo`
//!
//! Shows a live scenario over one week:
//!   - buys coffee (round-up)
//!   - gets salary (10%)
//!   - every workday (20 USD)
//! until the goal is reached, then the pot unlocks.

use auto_save_pot::contract::{PaymentEvent, Rule, SavingsPot};
use auto_save_pot::money::{fmt, Cents};
use auto_save_pot::runtime::{Env, Ledger};
use auto_save_pot::sim::{LogNotifier, MemLedger, MockCalendar, SimClock};

const USD: Cents = 100; // 1 USD = 100 cents

fn main() {
    // ---- Sim setup (in Rialo this is replaced by the real SDK) ----
    let mut ledger = MemLedger::new();
    ledger.fund("oussama", 2000 * USD); // the user has 2000 USD in the wallet
    let calendar = MockCalendar::new();
    let clock = SimClock::new(0); // start at day 0 (Monday)
    let mut notifier = LogNotifier::new();

    // ---- The user picks their rules ----
    let mut pot = SavingsPot::new(
        "oussama",
        300 * USD, // goal: 300 USD
        vec![
            Rule::RoundUp,
            Rule::PerCategory { category: "coffee".into(), amount: 5 * USD },
            Rule::Percentage { category: "salary".into(), bps: 1000 }, // 10%
            Rule::DailyWorkday { amount: 20 * USD },
        ],
    );

    println!("=== Auto-Save Pot (demo on a Rialo-style runtime) ===");
    println!("Goal: {}\n", fmt(pot.goal));

    // ---- A week of events ----
    // Helper so we do not rebuild Env every time.
    macro_rules! env {
        () => {
            Env {
                ledger: &mut ledger,
                api: &calendar,
                clock: &clock,
                notifier: &mut notifier,
            }
        };
    }

    for day in 0..14u64 {
        clock.set(day);
        let weekday_name = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][(day % 7) as usize];

        // 1) Daily timer (workday save). The contract calls the native API.
        let t = pot.on_daily_timer(&mut env!()).unwrap();

        // 2) Payment events for this day
        let mut events: Vec<PaymentEvent> = vec![];
        // buys coffee for 12.50 every day
        events.push(PaymentEvent { category: "coffee".into(), amount: 1250 });
        // on day 4 (Friday) the salary of 1200 USD arrives
        if day == 4 {
            events.push(PaymentEvent { category: "salary".into(), amount: 1200 * USD });
        }

        let mut day_added = t.added;
        for ev in &events {
            let o = pot.on_payment_event(&mut env!(), ev).unwrap();
            day_added += o.added;
        }

        println!(
            "Day {:>2} ({}) | timer+events added: {:>8} | balance: {:>9} | {}",
            day,
            weekday_name,
            fmt(day_added),
            fmt(pot.balance),
            if pot.locked { "locked" } else { "OPEN" }
        );

        if !pot.locked {
            println!("\n>>> Goal reached on day {}! The pot unlocked.", day);
            break;
        }
    }

    // ---- The user withdraws ----
    println!("\nMessages to the user:");
    for (to, msg) in &notifier.messages {
        println!("  [{}] {}", to, msg);
    }

    let got = pot.try_withdraw(&mut env!()).unwrap();
    println!("\nThe user withdrew: {}", fmt(got));
    println!("Wallet balance now: {}", fmt(ledger.balance_of(&"oussama".to_string())));
}
