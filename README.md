# Auto-Save Pot

![License](https://img.shields.io/badge/license-MIT-blue)
![Rust](https://img.shields.io/badge/Rust-1.95-orange?logo=rust&logoColor=white)
![Tests](https://img.shields.io/badge/tests-12%20passing-brightgreen)
![Built on](https://img.shields.io/badge/built%20on-Rialo-7b61ff)

An app that saves your money automatically based on rules you pick (round-up,
daily-workday, percentage of salary, ...). Each pot stays locked until it
reaches its goal. It is built for [Rialo](https://www.rialo.io), so it relies
on Rialo's native primitives instead of bots, oracles, and cron jobs:

- **event-driven**: a purchase event triggers the contract directly,
- **native API calls**: the contract asks a calendar API itself (no oracle),
- **native timers**: the contract schedules a daily save on its own,
- **async sleep/wake**: it waits for triggers without burning resources.

This repo is a **prototype testable locally** (no network, no faucet). The
contract logic is decoupled from the runtime, so when Rialo access is ready we
swap only the runtime and the contract stays the same.

## Screenshots

| Dark | Light |
|------|-------|
| ![Dark theme](docs/screenshot-dark.jpg) | ![Light theme](docs/screenshot-light.jpg) |

A creative web UI (GSAP): a liquid-fill jar with animated waves, dropping-coin
animations on save, animated counters, confetti on goal reached, and a
light/dark theme toggle.

## Features

- **Rules**: round-up, per-category, daily-workday, percentage (salary).
- **Multi-pot**: a vault with many pots (car, vacation, emergency, ...).
- **Interest/staking**: added to the balance every 30 days (Rialo: native yield call).
- **Lock**: the pot is locked until the goal (or a deadline).
- **Penalty**: early withdraw sends 10% to a charity pool.
- **Emergency**: withdraw with no penalty in an emergency.

## How it works (mapping to Rialo)

| In this prototype | In real Rialo |
|---|---|
| `on_payment_event()` | `on_event(PaymentDetected {..})`, event-driven, no bot |
| `on_daily_timer()` | `on_timer(daily_at_8am)`, native timer, no cron |
| `env.api.is_workday()` | native web API call, no oracle/middleware |
| `MemLedger` | native token movement inside the protocol |
| `MockCalendar` | an official calendar API (direct call) |
| async sleep/wake | the contract sleeps and wakes on a trigger |

## Project layout

| Path | What it does |
|---|---|
| `src/money.rs` | money helpers (cents, round-up, bps) |
| `src/runtime.rs` | the traits: Ledger, ApiClient, Clock, Notifier |
| `src/contract.rs` | the pot logic (portable to Rialo) |
| `src/vault.rs` | multi-pot manager |
| `src/sim.rs` | local simulator with mocks (swapped for the Rialo SDK later) |
| `src/main.rs` | runnable demo |
| `src/bin/cli.rs` | interactive CLI |
| `web/index.html` | animated web UI (mirrors the contract logic) |
| `tests/savings.rs` | integration tests |

## Run locally

```bash
cargo test                          # 12 tests (full logic)
cargo run --bin demo                # live one-week scenario
cargo run --bin cli                 # interactive CLI (open/pay/day/withdraw)

# Web UI:
python -m http.server 8000 --directory web
# then open http://127.0.0.1:8000/
```

### CLI commands

```
open <name> <goal_usd> [interest_bps]   create a new pot
fund <usd>                              add money to wallet
pay <category> <usd>                    send a payment (ex: pay coffee 12.50)
day [n]                                 advance n days
status                                  show pots
emergency <name>                        declare emergency
withdraw <name>                         withdraw funds
help / quit
```

## Roadmap

1. WASM bridge: compile the Rust contract to WASM so the web UI uses the real
   logic (one source of truth, no duplicated JS).
2. Rialo SDK integration: replace `sim.rs` with the real Rialo runtime and
   deploy to DevNet/Testnet.
3. CI with GitHub Actions running `cargo test` on every push.
4. More features: group pot, deadline countdown, recurring goals.

## License

MIT, see [LICENSE](LICENSE).
