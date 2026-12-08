//! Template filters for money, counts and ratings.
//!
//! Dates use the framework's `date` filter in the templates. Money and counts are formatted by
//! hand because the standard library has no locale-aware number formatting.

use std::fmt::{self, Display, Formatter};

/// The `money` filter: an amount in cents, like `$1,234.50`.
pub fn money(cents: u64) -> String {
    Money(cents).to_string()
}

/// The `count` filter: an integer with thousands separators, like `1,204`.
pub fn count(value: u64) -> String {
    Count(value).to_string()
}

/// The `rating` filter: a rating with one decimal, like `4.0`.
pub fn rating(value: f64) -> String {
    format!("{value:.1}")
}

struct Money(u64);

impl Display for Money {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "${}.{:02}", Count(self.0 / 100), self.0 % 100)
    }
}

struct Count(u64);

impl Display for Count {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.0 < 1000 {
            return write!(f, "{}", self.0);
        }
        write!(f, "{},{:03}", Count(self.0 / 1000), self.0 % 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_groups_thousands_and_pads_cents() {
        assert_eq!(money(5), "$0.05");
        assert_eq!(money(123_450), "$1,234.50");
        assert_eq!(money(100_000_000), "$1,000,000.00");
    }

    #[test]
    fn count_pads_inner_groups() {
        assert_eq!(count(999), "999");
        assert_eq!(count(1_004), "1,004");
        assert_eq!(count(12_000_070), "12,000,070");
    }

    #[test]
    fn rating_keeps_one_decimal() {
        assert_eq!(rating(4.0), "4.0");
        assert_eq!(rating(4.3), "4.3");
    }
}
