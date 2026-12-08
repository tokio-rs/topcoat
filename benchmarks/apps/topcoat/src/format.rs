//! Formatting of money, counts, ratings and dates for the storefront.
//!
//! Each value renders directly into the page as a view fragment, so
//! formatting it does not allocate.

use std::{
    fmt::{self, Display, Write as _},
    io::Cursor,
};

use time::{
    Date, OffsetDateTime, format_description::BorrowedFormatItem, macros::format_description,
};
use topcoat::{
    context::Cx,
    view::{AttributeValueFragment, Formatter, NodeFragment},
};

/// An amount of money in cents, formatted like `$1,234.50`.
pub struct Money(pub u64);

impl Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "${}.{:02}", Count(self.0 / 100), self.0 % 100)
    }
}

impl NodeFragment for Money {
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        write!(f, "{self}").expect("money formats without error");
    }
}

/// An integer formatted with thousands separators, like `1,204`.
pub struct Count(pub u64);

impl Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 < 1000 {
            return write!(f, "{}", self.0);
        }
        write!(f, "{},{:03}", Count(self.0 / 1000), self.0 % 1000)
    }
}

impl NodeFragment for Count {
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        write!(f, "{self}").expect("counts format without error");
    }
}

/// A rating with one decimal, like `4.0`.
#[derive(Clone, Copy)]
pub struct Rating(pub f64);

impl Display for Rating {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.1}", self.0)
    }
}

impl NodeFragment for Rating {
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        write!(f, "{self}").expect("ratings format without error");
    }
}

impl AttributeValueFragment for Rating {
    fn attribute_present(&self) -> bool {
        true
    }

    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        write!(f, "{self}").expect("ratings format without error");
    }
}

/// A calendar date, like `Mar 4, 2026`.
const SHORT_DATE: &[BorrowedFormatItem<'_>] =
    format_description!("[month repr:short] [day padding:none], [year]");

/// A UTC timestamp, like `Mar 4, 2026 14:05`.
const SHORT_DATE_TIME: &[BorrowedFormatItem<'_>] =
    format_description!("[month repr:short] [day padding:none], [year] [hour]:[minute]");

/// A date in ISO 8601 form, like `2026-03-04`, for `datetime` attributes.
const ISO_DATE: &[BorrowedFormatItem<'_>] = format_description!("[year]-[month]-[day]");

/// A UTC timestamp in ISO 8601 form, like `2026-03-04T14:05Z`, for `datetime` attributes.
const ISO_DATE_TIME: &[BorrowedFormatItem<'_>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]Z");

/// Formats a date like `Mar 4, 2026`.
pub fn short_date(date: Date) -> FormattedDate {
    FormattedDate::new(|out| date.format_into(out, SHORT_DATE))
}

/// Formats a UTC timestamp like `Mar 4, 2026 14:05`.
pub fn short_date_time(time: OffsetDateTime) -> FormattedDate {
    FormattedDate::new(|out| time.format_into(out, SHORT_DATE_TIME))
}

/// Formats a date like `2026-03-04`.
pub fn iso_date(date: Date) -> FormattedDate {
    FormattedDate::new(|out| date.format_into(out, ISO_DATE))
}

/// Formats a UTC timestamp like `2026-03-04T14:05Z`.
pub fn iso_date_time(time: OffsetDateTime) -> FormattedDate {
    FormattedDate::new(|out| time.format_into(out, ISO_DATE_TIME))
}

/// A date or timestamp formatted by `time`, held inline instead of in a
/// `String`.
pub struct FormattedDate {
    bytes: [u8; Self::CAPACITY],
    len: usize,
}

impl FormattedDate {
    /// Room for the longest format, like `Sep 30, 2026 14:05`.
    const CAPACITY: usize = 24;

    /// Runs `format`, which writes the date with `time`'s formatter.
    fn new(
        format: impl FnOnce(&mut Cursor<&mut [u8]>) -> Result<usize, time::error::Format>,
    ) -> Self {
        let mut bytes = [0; Self::CAPACITY];
        let len = format(&mut Cursor::new(&mut bytes)).expect("dates format without error");
        Self { bytes, len }
    }

    /// Returns the formatted text.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).expect("the date formats are ASCII")
    }
}

impl NodeFragment for FormattedDate {
    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self.as_str());
    }
}

impl AttributeValueFragment for FormattedDate {
    fn attribute_present(&self) -> bool {
        true
    }

    fn fmt(self, _cx: &Cx, f: &mut Formatter<'_>) {
        f.write_str(self.as_str());
    }
}

#[cfg(test)]
mod tests {
    use time::macros::{date, datetime};

    use super::*;

    #[test]
    fn money_groups_thousands_and_pads_cents() {
        assert_eq!(Money(5).to_string(), "$0.05");
        assert_eq!(Money(123_450).to_string(), "$1,234.50");
        assert_eq!(Money(100_000_000).to_string(), "$1,000,000.00");
    }

    #[test]
    fn count_pads_inner_groups() {
        assert_eq!(Count(999).to_string(), "999");
        assert_eq!(Count(1_004).to_string(), "1,004");
        assert_eq!(Count(12_000_070).to_string(), "12,000,070");
    }

    #[test]
    fn dates_drop_leading_zeros_from_days_only() {
        assert_eq!(short_date(date!(2026 - 03 - 04)).as_str(), "Mar 4, 2026");
        assert_eq!(
            short_date_time(datetime!(2026-03-04 04:05 UTC)).as_str(),
            "Mar 4, 2026 04:05"
        );
    }

    #[test]
    fn the_longest_dates_fit() {
        assert_eq!(
            short_date_time(datetime!(2026-09-30 23:59 UTC)).as_str(),
            "Sep 30, 2026 23:59"
        );
    }

    #[test]
    fn iso_forms_pad_every_field() {
        assert_eq!(iso_date(date!(2026 - 03 - 04)).as_str(), "2026-03-04");
        assert_eq!(
            iso_date_time(datetime!(2026-03-04 04:05:59 UTC)).as_str(),
            "2026-03-04T04:05Z"
        );
    }
}
