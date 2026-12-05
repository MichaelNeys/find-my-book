//! Codes on the stickers visitors scan.

use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::node::Node;
use crate::timestamp::Timestamp;

/// A code printed on a sticker; scanning it gives the visitor's position.
///
/// A code is never reused: when it loses its node it is retired, and the PWA
/// tells the visitor it is no longer valid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QrCode {
    /// The non-guessable code on the sticker.
    pub code: String,
    /// The node the code points to; `None` for a sticker that is not assigned
    /// yet, and for a retired code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<Key<Node>>,
    /// When the code went out of use; `None` while it is in use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_at: Option<Timestamp>,
}
