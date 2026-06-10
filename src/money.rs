//! Money helpers. Everything uses integer `Cents` so we never put floats in
//! money math (floats in money == bugs). 1 USD = 100 cents.

/// Amount in cents (minor units). $47.00 = 4700 cents.
pub type Cents = u64;

/// Basis points (1/10000). 10% = 1000 bps. Used for penalty / percentage rules.
pub type Bps = u32;

/// How much to add to round up to a whole dollar (round-up).
/// Example: 4700 -> 0, 4730 -> 70, 4701 -> 99.
pub fn round_up_remainder(amount: Cents) -> Cents {
    let rem = amount % 100;
    if rem == 0 {
        0
    } else {
        100 - rem
    }
}

/// Apply a percentage in bps (floor). 5000 cents @ 1000 bps (10%) = 500.
pub fn apply_bps(amount: Cents, bps: Bps) -> Cents {
    // u128 to avoid overflow in the multiplication
    ((amount as u128 * bps as u128) / 10_000u128) as Cents
}

/// Format for display: 4730 -> "$47.30"
pub fn fmt(amount: Cents) -> String {
    format!("${}.{:02}", amount / 100, amount % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_up_works() {
        assert_eq!(round_up_remainder(4700), 0);
        assert_eq!(round_up_remainder(4730), 70);
        assert_eq!(round_up_remainder(4701), 99);
        assert_eq!(round_up_remainder(0), 0);
    }

    #[test]
    fn bps_works() {
        assert_eq!(apply_bps(5000, 1000), 500); // 10%
        assert_eq!(apply_bps(5000, 0), 0);
        assert_eq!(apply_bps(333, 1000), 33); // floor
    }
}
