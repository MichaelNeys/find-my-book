//! Points in time, always in UTC.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use time::PrimitiveDateTime;
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;

/// The only accepted format: ISO 8601 in UTC, to the second (`2026-11-29T14:00:00Z`).
///
/// It is the same format the database checks, so a time read from a
/// snapshot can be stored without conversion.
const FORMAT: &[BorrowedFormatItem<'static>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]Z");

/// A point in time in UTC, to the second.
///
/// Only real dates and times are accepted (`2026-02-31` is not). Timestamps
/// compare in time order. `core` never reads the clock: the current time is
/// always passed in by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Timestamp(PrimitiveDateTime);

/// Error for text that is not a valid UTC timestamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimestampError {
    /// The text that could not be read.
    text: String,
}

impl fmt::Display for TimestampError {
    /// Writes which text is not a timestamp and what is expected.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:?} is not a UTC time like 2026-11-29T14:00:00Z",
            self.text
        )
    }
}

impl std::error::Error for TimestampError {}

impl Timestamp {
    /// Reads a timestamp from its text.
    ///
    /// # Arguments
    ///
    /// * `text` - A UTC time such as `2026-11-29T14:00:00Z`.
    ///
    /// # Returns
    ///
    /// The timestamp.
    ///
    /// # Errors
    ///
    /// Returns a [`TimestampError`] if `text` is not in the format above or is
    /// not a real date and time.
    pub fn parse(text: &str) -> Result<Self, TimestampError> {
        PrimitiveDateTime::parse(text, FORMAT)
            .map(Self)
            .map_err(|_| TimestampError {
                text: text.to_owned(),
            })
    }
}

impl fmt::Display for Timestamp {
    /// Writes the timestamp in the format it is read in.
    ///
    /// # Panics
    ///
    /// Never panics: every valid timestamp fits the format.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = self.0.format(FORMAT).map_err(|_| fmt::Error)?;
        formatter.write_str(&text)
    }
}

impl Serialize for Timestamp {
    /// Writes the timestamp as a JSON string.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    /// Reads the timestamp from a JSON string.
    ///
    /// # Errors
    ///
    /// Returns an error if the string is not a valid UTC timestamp.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Checks that a valid time is read and written back unchanged.
    #[test]
    fn parse_round_trips_valid_time() {
        let text = "2028-02-29T09:00:00Z";

        let timestamp = Timestamp::parse(text).unwrap();

        assert_eq!(timestamp.to_string(), text);
    }

    /// Checks that dates and times that do not exist are rejected.
    #[test]
    fn parse_rejects_impossible_values() {
        let texts = [
            "2026-02-31T12:00:00Z",
            "2026-11-29T29:59:59Z",
            "2027-02-29T00:00:00Z",
        ];

        let results: Vec<bool> = texts
            .iter()
            .map(|text| Timestamp::parse(text).is_err())
            .collect();

        assert_eq!(results, [true, true, true]);
    }

    /// Checks that other formats are rejected: only UTC with `Z`, to the second.
    #[test]
    fn parse_rejects_other_formats() {
        let texts = [
            "2026-11-29 14:00:00",
            "2026-11-29T14:00:00+01:00",
            "2026-11-29T14:00:00.5Z",
        ];

        let results: Vec<bool> = texts
            .iter()
            .map(|text| Timestamp::parse(text).is_err())
            .collect();

        assert_eq!(results, [true, true, true]);
    }

    /// Checks that timestamps compare in time order.
    #[test]
    fn timestamps_compare_in_time_order() {
        let earlier = Timestamp::parse("2026-12-31T23:59:59Z").unwrap();
        let later = Timestamp::parse("2027-01-01T00:00:00Z").unwrap();

        let is_ordered = earlier < later;

        assert!(is_ordered);
    }
}
