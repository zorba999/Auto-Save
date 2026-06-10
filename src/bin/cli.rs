//! Interactive CLI: `cargo run --bin cli`
//!
//! Play with the app from the terminal:
//!   open <name> <goal_usd> [interest_bps]  -> create a new pot
//!   fund <usd>                             -> add money to your wallet
//!   pay <category> <usd>                   -> send a payment (event)  ex: pay coffee 12.50
//!   day [n]                                -> advance n days (timer runs)
//!   status                                 -> show all pots
//!   emergency <name>                       -> declare emergency (withdraw with no penalty)
//!   withdraw <name>                        -> withdraw funds from a pot
//!   help / quit

use std::io::{self, Write};

use auto_save_pot::contract::{PaymentEvent, Rule, SavingsPot};
use auto_save_pot::money::{fmt, Cents};
use auto_save_pot::runtime::{Clock, Env, Ledger};
use auto_save_pot::sim::{LogNotifier, MemLedger, MockCalendar, SimClock};
use auto_save_pot::vault::Vault;

const USD: Cents = 100;
const USER: &str = "u";

fn main() {
    let mut ledger = MemLedger::new();
    ledger.fund(USER, 0);
    ledger.fund("yield_source", 1_000_000 * USD); // staking-rewards pool
    let calendar = MockCalendar::new();
    let clock = SimClock::new(0);
    let mut notifier = LogNotifier::new();
    let mut vault = Vault::new();

    println!("=== Auto-Save Pot CLI (Rialo-style sim) ===");
    println!("Type 'help' to see the commands. 'quit' to exit.\n");
    print_prompt(&clock);

    let stdin = io::stdin();
    let mut line = String::new();
    while stdin.read_line(&mut line).unwrap_or(0) > 0 {
        let input = line.trim().to_string();
        line.clear();
        if input.is_empty() {
            print_prompt(&clock);
            continue;
        }

        let parts: Vec<&str> = input.split_whitespace().collect();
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

        match parts[0] {
            "help" => print_help(),
            "quit" | "exit" => {
                println!("Bye!");
                break;
            }
            "fund" => match parse_usd(parts.get(1)) {
                Some(c) => {
                    ledger.fund(USER, c);
                    println!("Added {} to wallet. Balance: {}", fmt(c), fmt(ledger.balance_of(&USER.to_string())));
                }
                None => println!("Usage: fund <usd>   (ex: fund 2000)"),
            },
            "open" => {
                let name = parts.get(1).copied();
                let goal = parse_usd(parts.get(2));
                let interest = parts.get(3).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                match (name, goal) {
                    (Some(n), Some(g)) => {
                        let pot = SavingsPot::new(
                            USER,
                            g,
                            vec![
                                Rule::RoundUp,
                                Rule::PerCategory { category: "coffee".into(), amount: 5 * USD },
                                Rule::Percentage { category: "salary".into(), bps: 1000 },
                                Rule::DailyWorkday { amount: 20 * USD },
                            ],
                        )
                        .with_interest(interest);
                        vault.add_pot(n, pot);
                        println!(
                            "Pot '{}' opened. Goal: {} | interest: {} bps/month",
                            n, fmt(g), interest
                        );
                        println!("  Rules: round-up + coffee $5 + salary 10% + $20/workday");
                    }
                    _ => println!("Usage: open <name> <goal_usd> [interest_bps]"),
                }
            }
            "pay" => {
                let cat = parts.get(1).copied();
                let amt = parse_usd(parts.get(2));
                match (cat, amt) {
                    (Some(c), Some(a)) => {
                        let ev = PaymentEvent { category: c.to_string(), amount: a };
                        match vault.on_payment_event(&mut env!(), &ev) {
                            Ok(added) => println!("Payment '{}' {} -> saved: {}", c, fmt(a), fmt(added)),
                            Err(e) => println!("Error: {:?} (enough funds in wallet?)", e),
                        }
                    }
                    _ => println!("Usage: pay <category> <usd>   (ex: pay coffee 12.50)"),
                }
            }
            "day" => {
                let n: u64 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
                let mut total = 0;
                for _ in 0..n {
                    clock.advance(1);
                    match vault.on_daily_timer(&mut env!()) {
                        Ok(added) => total += added,
                        Err(e) => {
                            println!("Error on day {}: {:?}", clock.today(), e);
                            break;
                        }
                    }
                }
                println!("Advanced {} day(s). Now day = {}. Saved: {}", n, clock.today(), fmt(total));
            }
            "emergency" => match parts.get(1) {
                Some(n) => {
                    if let Some(pot) = vault.pots.get_mut(*n) {
                        pot.declare_emergency();
                        println!("Pot '{}': emergency mode ON (withdraw now has no penalty).", n);
                    } else {
                        println!("No pot named '{}'.", n);
                    }
                }
                None => println!("Usage: emergency <name>"),
            },
            "withdraw" => match parts.get(1) {
                Some(n) => match vault.withdraw(&mut env!(), n) {
                    Ok(got) => println!("Withdrew {} from pot '{}'. Wallet: {}", fmt(got), n, fmt(ledger.balance_of(&USER.to_string()))),
                    Err(e) => println!("Error: {:?}", e),
                },
                None => println!("Usage: withdraw <name>"),
            },
            "status" => print_status(&vault, &ledger, &clock),
            other => println!("Unknown command '{}'. Type 'help'.", other),
        }
        print_prompt(&clock);
    }
}

/// Parse an amount from USD (ex "12.50") to cents (1250).
fn parse_usd(s: Option<&&str>) -> Option<Cents> {
    let s = s?;
    let v: f64 = s.parse().ok()?;
    if v < 0.0 {
        return None;
    }
    Some((v * 100.0).round() as Cents)
}

fn print_prompt(clock: &SimClock) {
    print!("[day {}] > ", clock.today());
    io::stdout().flush().ok();
}

fn print_status(vault: &Vault, ledger: &MemLedger, clock: &SimClock) {
    println!("--- STATUS (day {}) ---", clock.today());
    println!("Wallet: {}", fmt(ledger.balance_of(&USER.to_string())));
    if vault.pots.is_empty() {
        println!("(no pots. run 'open <name> <goal_usd>')");
    }
    for (name, pot) in &vault.pots {
        let pct = if pot.goal > 0 { pot.balance * 100 / pot.goal } else { 0 };
        let bar = progress_bar(pct);
        println!(
            "  {:<12} {} {:>3}%  {} / {}  [{}]",
            name,
            bar,
            pct.min(100),
            fmt(pot.balance),
            fmt(pot.goal),
            if pot.locked { if pot.emergency { "EMERGENCY" } else { "locked" } } else { "OPEN" }
        );
    }
    println!("Total saved: {}", fmt(vault.total_saved()));
    println!("-----------------------");
}

fn progress_bar(pct: Cents) -> String {
    let filled = (pct.min(100) / 5) as usize; // 20 chars
    format!("[{}{}]", "#".repeat(filled), "-".repeat(20 - filled))
}

fn print_help() {
    println!(
        "Commands:
  open <name> <goal_usd> [interest_bps]   create a new pot
  fund <usd>                              add money to wallet
  pay <category> <usd>                    send a payment (ex: pay coffee 12.50, pay salary 1200)
  day [n]                                 advance n days
  status                                  show pots
  emergency <name>                        declare emergency
  withdraw <name>                         withdraw funds
  help / quit"
    );
}
