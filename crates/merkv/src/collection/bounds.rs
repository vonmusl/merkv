//! The bounds of a collection (`specs/002-collections` FR-012): how many entries it holds and how many
//! bytes of entries — their canonical encodings —, counted as entries come and go, and the rule that a
//! new key must fit both while a held key may be replaced whenever the bytes after stay within bound.

use crate::entry::Entry;
use crate::key_text;

/// What a collection holds, counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Usage {
    /// Entries held.
    pub(crate) entries: u64,
    /// Bytes of their encodings.
    pub(crate) bytes: u64,
}

impl Usage {
    /// The count after `entry` is taken in.
    pub(crate) fn with(self, entry: &Entry) -> Usage {
        Usage { entries: self.entries + 1, bytes: self.bytes + entry.encoded().len() as u64 }
    }

    /// The count after `entry` is taken out.
    pub(crate) fn without(self, entry: &Entry) -> Usage {
        Usage { entries: self.entries - 1, bytes: self.bytes - entry.encoded().len() as u64 }
    }
}

/// A collection's bounds, as its configuration set them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bounds {
    /// The most entries it holds.
    pub(crate) entries: u64,
    /// The most bytes of entries it holds.
    pub(crate) bytes: u64,
}

/// Which bound leaves no room, with the numbers that show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Full {
    /// A new key past the bound on entries.
    Entries { bound: u64 },
    /// More bytes than the bound on bytes.
    Bytes { after: u64, bound: u64 },
}

impl Full {
    /// Says which bound, for which key, as a refusal's reason.
    pub(crate) fn reason(self, key: &[u8]) -> String {
        let key = key_text(key);
        match self {
            Full::Entries { bound } => format!("the key {key} is new, and the collection holds its bound of {bound} entries"),
            Full::Bytes { after, bound } => {
                format!("keeping the key {key} would bring the collection to {after} bytes of entries, over its bound of {bound}")
            }
        }
    }
}

/// Whether an entry of `size` bytes fits for a key that holds `held`: a new key must fit both bounds;
/// a held key only the bytes after the replacement.
pub(crate) fn fits(bounds: Bounds, usage: Usage, held: Option<&Entry>, size: u64) -> Result<(), Full> {
    let freed = held.map_or(0, |held| held.encoded().len() as u64);
    if held.is_none() && usage.entries >= bounds.entries {
        return Err(Full::Entries { bound: bounds.entries });
    }
    let after = usage.bytes - freed + size;
    if after > bounds.bytes {
        return Err(Full::Bytes { after, bound: bounds.bytes });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::Stamp;
    use crate::testing::{signed, throwaway};

    /// Each bound is reached: a new key is refused at the bound on entries or on bytes; a held key is
    /// replaced when the bytes after fit, and refused when they do not.
    #[test]
    fn a_full_collection_keeps_the_keys_it_has() {
        let author = throwaway(1);
        let small = signed(&author, [0; 32], b"k", Stamp::default(), b"v");
        let large = signed(&author, [0; 32], b"k", Stamp::default(), &[0; 100]);
        let size = |entry: &Entry| entry.encoded().len() as u64;
        let bounds = Bounds { entries: 2, bytes: 1_000 };
        let full = Usage { entries: 2, bytes: 2 * size(&small) };
        assert_eq!(fits(bounds, full, None, size(&small)), Err(Full::Entries { bound: 2 }));
        assert_eq!(fits(bounds, full, Some(&small), size(&large)), Ok(()));
        let tight = Bounds { entries: 10, bytes: size(&small) * 2 };
        assert!(matches!(fits(tight, full, None, size(&small)), Err(Full::Bytes { .. })));
        assert!(matches!(fits(tight, full, Some(&small), size(&large)), Err(Full::Bytes { .. })));
        assert_eq!(fits(tight, full, Some(&small), size(&small)), Ok(()));
        assert_eq!(full.without(&small).with(&large).bytes, size(&small) + size(&large));
        assert!(Full::Entries { bound: 2 }.reason(b"net/mtu").contains("net/mtu"), "the reason names the key");
    }
}
