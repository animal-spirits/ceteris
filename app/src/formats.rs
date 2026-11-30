//! Numbers and dates in the locale's CLDR rules through ICU4X (ADR 0220, #844 item 4). The
//! shipped `en`, and `pseudo` with it, formats as CLDR's international English (`en-001`): day
//! before month, as the rest of the app writes dates. Each thread builds its formatters on first
//! use and again when [`crate::strings::set_locale`] changes the locale.

use std::cell::RefCell;
use std::rc::Rc;

use icu_calendar::{Date, Gregorian};
use icu_datetime::FixedCalendarDateTimeFormatter;
use icu_datetime::fieldsets::YMD;
use icu_decimal::input::{Decimal, FloatPrecision};
use icu_decimal::{CompactDecimalFormatter, DecimalFormatter};
use icu_locale_core::Locale;

use crate::strings::{locale, tr};

struct Formatters {
    decimal: DecimalFormatter,
    compact: CompactDecimalFormatter,
    date: FixedCalendarDateTimeFormatter<Gregorian, YMD>,
}

impl Formatters {
    fn new(strings_locale: &str) -> Self {
        // Another shipped locale's Fluent id is its CLDR id.
        let cldr: Locale = match strings_locale {
            "en" | "pseudo" => "en-001",
            other => other,
        }
        .parse()
        .expect("a CLDR locale id");
        Self {
            decimal: DecimalFormatter::try_new((&cldr).into(), Default::default())
                .expect("compiled data covers every shipped locale"),
            compact: CompactDecimalFormatter::try_new_short((&cldr).into(), Default::default())
                .expect("compiled data covers every shipped locale"),
            date: FixedCalendarDateTimeFormatter::try_new((&cldr).into(), YMD::medium())
                .expect("compiled data covers every shipped locale"),
        }
    }
}

thread_local! {
    static CURRENT: RefCell<Option<(&'static str, Rc<Formatters>)>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&Formatters) -> R) -> R {
    let locale = locale();
    let formatters = CURRENT.with(|c| {
        let mut current = c.borrow_mut();
        match current.as_ref() {
            Some((l, fs)) if *l == locale => fs.clone(),
            _ => {
                let fs = Rc::new(Formatters::new(locale));
                *current = Some((locale, fs.clone()));
                fs
            }
        }
    });
    f(&formatters)
}

fn decimal_of(x: f64) -> Option<Decimal> {
    Decimal::try_from_f64(x, FloatPrecision::RoundTrip).ok()
}

/// `x` with the locale's grouping and decimal separator and at most `digits` decimals, trailing
/// zeros dropped; not a number shows as such.
pub fn decimal(x: f64, digits: u8) -> String {
    let Some(mut d) = decimal_of(x) else {
        return tr("not-a-number", &[]);
    };
    d.round(-i16::from(digits));
    d.absolute.trim_end();
    if d.absolute.is_zero() {
        d = Decimal::from(0);
    }
    with(|f| f.decimal.format_to_string(&d))
}

/// `x` with the locale's grouping and decimal separator and exactly `digits` decimals.
pub fn fixed(x: f64, digits: u8) -> String {
    let Some(mut d) = decimal_of(x) else {
        return tr("not-a-number", &[]);
    };
    let position = -i16::from(digits);
    d.round(position);
    d.absolute.trim_end();
    if d.absolute.is_zero() {
        d = Decimal::from(0);
    }
    d.absolute.pad_end(position);
    with(|f| f.decimal.format_to_string(&d))
}

/// A share as a whole percentage ("35%" in English).
pub fn percent(share: f64) -> String {
    tr("percent", &[("value", &fixed(share * 100.0, 0))])
}

/// Bytes in decimal units with one decimal, as providers state them ("6.0 MB" in English).
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["size-b", "size-kb", "size-mb", "size-gb"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    let digits = if unit == 0 { 0 } else { 1 };
    tr(UNITS[unit], &[("value", &fixed(value, digits))])
}

/// Three significant figures in the locale's short compact form ("56.7M" in English).
pub fn compact(x: f64) -> String {
    let Some(mut d) = decimal_of(x) else {
        return tr("not-a-number", &[]);
    };
    if d.absolute.is_zero() {
        return decimal(0.0, 0);
    }
    d.round(d.absolute.nonzero_magnitude_start() - 2);
    let magnitude = d.absolute.nonzero_magnitude_start();
    with(|f| {
        let exponent = f.compact.compact_exponent_for_magnitude(magnitude);
        d.absolute.multiply_pow10(-i16::from(exponent));
        d.absolute.trim_end();
        f.compact
            .format_with_exponent(&d, exponent)
            .map(|w| w.to_string())
            .unwrap_or_else(|_| f.decimal.format_to_string(&d))
    })
}

/// The locale's medium date of year, month (1 to 12) and day ("15 Mar 2000" in English).
pub fn date(year: i32, month: u8, day: u8) -> String {
    let date = Date::try_new_gregorian(year, month, day).expect("a calendar date");
    with(|f| f.date.format(&date).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_group_and_drop_trailing_zeros() {
        assert_eq!(decimal(1234567.0, 0), "1,234,567");
        assert_eq!(decimal(56.1, 1), "56.1");
        assert_eq!(decimal(3.0, 2), "3");
        assert_eq!(decimal(-282.0, 0), "-282");
        assert_eq!(decimal(1234.567, 2), "1,234.57");
        assert_eq!(decimal(-0.001, 2), "0");
        assert_eq!(decimal(f64::NAN, 2), "n/a");
    }

    #[test]
    fn fixed_pads_and_percent_and_size_use_their_units() {
        assert_eq!(fixed(0.5, 2), "0.50");
        assert_eq!(fixed(1234.0, 0), "1,234");
        assert_eq!(fixed(-0.001, 1), "0.0");
        assert_eq!(percent(0.354), "35%");
        assert_eq!(percent(-0.04), "-4%");
        assert_eq!(size(12), "12 B");
        assert_eq!(size(6_000_000), "6.0 MB");
        assert_eq!(size(480_000_000), "480.0 MB");
        assert_eq!(size(4_000_000_000_000), "4,000.0 GB");
    }

    #[test]
    fn compact_keeps_three_significant_figures() {
        assert_eq!(compact(1234.0), "1.23K");
        assert_eq!(compact(56_700_000.0), "56.7M");
        assert_eq!(compact(999_600.0), "1M");
        assert_eq!(compact(-0.5), "-0.5");
        assert_eq!(compact(0.0), "0");
        assert_eq!(compact(f64::NAN), "n/a");
    }

    #[test]
    fn dates_put_the_day_first() {
        assert_eq!(date(2000, 3, 15), "15 Mar 2000");
    }
}
