//! Keys that identify the objects in a snapshot.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Identifies one object of type `T` within a snapshot.
///
/// A key is opaque text. In a hand-made fixture it is readable
/// (`"floor-3-K01"`); in a snapshot the server builds, it is the database ID
/// as text (`"47"`). A key is not a code people see: a rack's code (`K01`)
/// is a separate field. The type parameter keeps keys of different kinds
/// apart, so a `Key<Rack>` cannot be passed where a `Key<Node>` is expected.
pub struct Key<T> {
    /// The text of the key.
    value: String,
    /// The kind of object the key points to; holds no data.
    kind: PhantomData<fn() -> T>,
}

impl<T> Key<T> {
    /// Creates a key from its text.
    ///
    /// # Arguments
    ///
    /// * `value` - The text of the key.
    ///
    /// # Returns
    ///
    /// The key.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            kind: PhantomData,
        }
    }

    /// Returns the text of the key.
    ///
    /// # Returns
    ///
    /// The key as it appears in the JSON.
    pub fn as_str(&self) -> &str {
        &self.value
    }
}

impl<T> Clone for Key<T> {
    /// Returns a copy of the key.
    fn clone(&self) -> Self {
        Self::new(self.value.clone())
    }
}

impl<T> fmt::Debug for Key<T> {
    /// Writes the key as quoted text.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}", self.value)
    }
}

impl<T> fmt::Display for Key<T> {
    /// Writes the text of the key.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.value)
    }
}

impl<T> PartialEq for Key<T> {
    /// Returns whether both keys have the same text.
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T> Eq for Key<T> {}

impl<T> PartialOrd for Key<T> {
    /// Compares the texts of both keys.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Key<T> {
    /// Compares the texts of both keys.
    fn cmp(&self, other: &Self) -> Ordering {
        self.value.cmp(&other.value)
    }
}

impl<T> Hash for Key<T> {
    /// Hashes the text of the key.
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl<T> Serialize for Key<T> {
    /// Writes the key as a JSON string.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.value)
    }
}

impl<'de, T> Deserialize<'de> for Key<T> {
    /// Reads the key from a JSON string.
    ///
    /// # Errors
    ///
    /// Returns an error if the value is not a string or is empty.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        if value.is_empty() {
            return Err(serde::de::Error::custom("a key cannot be empty"));
        }
        Ok(Self::new(value))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Marker type for the tests.
    struct Thing;

    /// Checks that a key is written and read back as plain JSON text.
    #[test]
    fn key_round_trips_as_json_string() {
        let key: Key<Thing> = Key::new("floor-3-K01");

        let json = serde_json::to_string(&key).unwrap();
        let back: Key<Thing> = serde_json::from_str(&json).unwrap();

        assert_eq!((json.as_str(), back), ("\"floor-3-K01\"", key));
    }

    /// Checks that an empty key is rejected.
    #[test]
    fn key_rejects_empty_text() {
        let result = serde_json::from_str::<Key<Thing>>("\"\"");

        assert!(result.is_err());
    }
}
