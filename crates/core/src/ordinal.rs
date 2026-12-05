//! The sort and uniqueness key of a level.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The decimal position of a level in its building: -1, 0, 1, 2, 3, 3.5, 4.
///
/// A raw `f64` cannot be compared for equality safely; this type only holds
/// finite numbers and compares them exactly, so "floor 4 exists once" can be
/// checked.
#[derive(Debug, Clone, Copy)]
pub struct Ordinal(f64);

impl Ordinal {
    /// Creates an ordinal.
    ///
    /// # Arguments
    ///
    /// * `value` - The position of the level, for example `3.5`.
    ///
    /// # Returns
    ///
    /// The ordinal, or `None` if `value` is not a finite number.
    pub fn new(value: f64) -> Option<Self> {
        // `-0.0` and `0.0` are the same floor, and SQLite treats them as equal
        // under UNIQUE; `total_cmp` would not, so store one of them.
        let value = if value == 0.0 { 0.0 } else { value };
        value.is_finite().then_some(Self(value))
    }

    /// Returns the ordinal as a number.
    ///
    /// # Returns
    ///
    /// The position of the level.
    pub fn value(self) -> f64 {
        self.0
    }
}

impl PartialEq for Ordinal {
    /// Returns whether both ordinals are exactly the same number.
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Ordinal {}

impl PartialOrd for Ordinal {
    /// Compares the positions of both levels.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ordinal {
    /// Compares the positions of both levels; total because both are finite.
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Hash for Ordinal {
    /// Hashes the exact bits of the number, matching [`Ordinal::eq`].
    ///
    /// Two finite numbers compare equal with `total_cmp` exactly when their
    /// bits are equal, and [`Ordinal::new`] never stores `-0.0`.
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

impl fmt::Display for Ordinal {
    /// Writes the ordinal as a number.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl Serialize for Ordinal {
    /// Writes the ordinal as a JSON number.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.0)
    }
}

impl<'de> Deserialize<'de> for Ordinal {
    /// Reads the ordinal from a JSON number.
    ///
    /// # Errors
    ///
    /// Returns an error if the value is not a finite number.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(deserializer)?;
        Self::new(value).ok_or_else(|| serde::de::Error::custom("an ordinal must be finite"))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Checks that a mezzanine sorts between the floors around it.
    #[test]
    fn ordinal_sorts_mezzanine_between_floors() {
        let mut ordinals = [4.0, 3.5, 3.0].map(|value| Ordinal::new(value).unwrap());

        ordinals.sort();

        assert_eq!(ordinals.map(Ordinal::value), [3.0, 3.5, 4.0]);
    }

    /// Checks that `-0.0` is the same ordinal as `0.0`, as in the database.
    #[test]
    fn ordinal_treats_negative_zero_as_zero() {
        let negative_zero = Ordinal::new(-0.0).unwrap();

        let ground_floor = Ordinal::new(0.0).unwrap();

        assert_eq!(negative_zero, ground_floor);
    }

    /// Checks that a JSON value that is not a number is rejected.
    #[test]
    fn ordinal_rejects_non_number_json() {
        let result = serde_json::from_str::<Ordinal>("\"3.5\"");

        assert!(result.is_err());
    }

    /// Checks that a number that is not finite is not an ordinal.
    #[test]
    fn ordinal_rejects_non_finite_number() {
        let result = Ordinal::new(f64::NAN);

        assert!(result.is_none());
    }
}
