//! What a collection publishes (`specs/002-collections` FR-013): every entry held, first, to a new
//! subscriber; then each change as the copy makes it — an entry kept or replaced, an entry taken out by
//! a hard removal with the reason, a refusal, an equivocation found.

use crate::entry::{Check, Entry, Proof};

/// Why an entry was taken out of a collection by a hard removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removal {
    /// The application asked (FR-007).
    Asked,
    /// A judgement refused it: a new one after a policy change (FR-010), the one at opening
    /// (`specs/003-storage` FR-004), or an equivocation of its author (`specs/001-entries` FR-011).
    Refused { check: Check, reason: String },
}

/// One thing a collection says to its subscribers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// An entry the collection held when the subscription began: these come first.
    Held(Entry),
    /// An entry kept, with the one it replaced.
    Kept { entry: Entry, replaced: Option<Entry> },
    /// An entry taken out by a hard removal, and why.
    Removed { key: Vec<u8>, entry: Entry, why: Removal },
    /// An entry refused, named by the digest of its bytes, with the check it failed and why.
    Refused { entry_digest: [u8; 32], check: Check, reason: String },
    /// A proof that an author equivocated.
    Equivocation(Proof),
    /// The subscription's last event: why it ended.
    Ended { why: String },
}
