# Auto-Save Pot - Rialo dApp (prototype)

An app that saves the user's money automatically based on rules they pick
(round-up, daily-workday, percentage of salary, ...). The pot stays locked
until the goal is reached.

This repo is a **prototype testable locally** (no network, no faucet). The
contract logic is decoupled from the runtime, so when Rialo access is ready we
only swap the runtime and the contract stays the same.

## Structure

| Module | What it does | Rialo equivalent |
|---|---|---|
| `src/money.rs` | money helpers (cents, round-up, bps) | - |
| `src/runtime.rs` | the traits: Ledger, ApiClient, Clock, Notifier | Rialo native primitives |
| `src/contract.rs` | the pot logic (portable) | smart contract |
| `src/vault.rs` | multi-pot manager (many goals) | a map inside the state |
| `src/sim.rs` | local simulator with mocks | Rialo SDK / real RPC |
| `src/main.rs` | runnable demo (`cargo run --bin demo`) | - |
| `src/bin/cli.rs` | interactive CLI (`cargo run --bin cli`) | - |
| `web/index.html` | web UI mockup (mirrors the contract) | front-end + SDK |
| `tests/savings.rs` | 10 scenarios | - |

## Features

- **Rules**: round-up, per-category, daily-workday, percentage (salary).
- **Multi-pot**: a vault with many pots (car, vacation, emergency, ...).
- **Interest/staking**: added to the balance every 30 days (Rialo: native yield call).
- **Lock**: the pot is locked until the goal (or a deadline).
- **Penalty**: early withdraw sends 10% to charity_pool.
- **Emergency**: withdraw with no penalty in an emergency.

## Mapping to Rialo tech

| In this prototype | In real Rialo |
|---|---|
| `on_payment_event()` | `on_event(PaymentDetected {..})`, event-driven, no bot |
| `on_daily_timer()` | `on_timer(daily_at_8am)`, native timer, no cron |
| `env.api.is_workday()` | native web API call, no oracle/middleware |
| `MemLedger` | native token movement inside the protocol |
| `MockCalendar` | an official calendar API (direct call) |
| async sleep/wake | the contract sleeps and wakes on a trigger |

## How to run

```bash
cargo test                          # 12 tests (full logic)
cargo run --bin demo                # live one-week scenario
cargo run --bin cli                 # interactive CLI (open/pay/day/withdraw)
# Web UI: open web/index.html in a browser (or the preview panel)
```

## Rules (the Rule enum)

- `RoundUp` - every purchase, round up to a whole dollar
- `PerCategory { category, amount }` - fixed amount per category
- `DailyWorkday { amount }` - amount every workday (uses the API)
- `Percentage { category, bps }` - a percentage per category

## Lock / Penalty

- The pot is locked until `balance >= goal` (or the `unlock_day` deadline).
- Early withdraw incurs a penalty (default 10%) sent to `charity_pool`.

## Next steps (once Rialo access is ready)

1. Replace `sim.rs` with trait implementations over the real Rialo SDK.
2. Wire the real APIs (bank/Plaid for payments, an official calendar).
3. Deploy on DevNet/Testnet with test tokens (faucet).
4. Build the UI (mobile/web) on top of the contract.
