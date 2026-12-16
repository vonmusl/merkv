//! merkv: a replicated key-value store of signed entries.
//!
//! An entry is a value for a key, signed by its author and stamped by a clock that needs no
//! synchronised time (`entry`). A collection holds entries under one identifier, judges every entry
//! before it keeps it — the policy, the validator, the bounds, the order — and publishes what it
//! keeps (`collection`). A storage keeps what a collection holds across restarts (`storage`). With the
//! feature `tokio`, `runtime` runs each collection's core on tokio; without it, the application
//! drives `collection::Core` itself.
//!
//! The specifications are `specs/001-entries`, `specs/002-collections` and `specs/003-storage`; the
//! documents in `docs/` explain how and why each module does what they ask.
#![forbid(unsafe_code)]

pub mod clock;
pub mod collection;
mod crypto;
pub mod encoding;
pub mod entry;
pub mod policy;
#[cfg(feature = "tokio")]
pub mod runtime;
pub mod signer;
pub mod storage;
#[cfg(test)]
mod testing;

pub use clock::{Clock, SystemClock};
pub use collection::{Check, Config, Event, Page, Removal, Removed, Verdict};
pub use entry::{Entry, Proof, Stamp, View};
pub use policy::{Grant, Policy, Refusal, Validator, WriterPolicy};
#[cfg(feature = "tokio")]
pub use runtime::{Collection, Store, Subscription};
pub use signer::{KeySigner, Signer, SignerError};
#[cfg(feature = "disk")]
pub use storage::disk::DiskStorage;
pub use storage::{Batch, Loaded, MemoryStorage, Storage, StorageError};

/// Writes `bytes` as lowercase hexadecimal: how errors and documents name identifiers and keys.
pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(DIGITS[usize::from(byte >> 4)] as char);
        text.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
    text
}

/// Names a 32-byte identifier or key in an error by its first eight bytes, which tell copies and
/// authors apart in practice without a line of 64 digits.
pub(crate) fn short(id: &[u8; 32]) -> String {
    format!("{}…", hex(&id[..8]))
}

/// Names an entry's key in an error: as text when it is printable ASCII, as `0x` and hexadecimal
/// otherwise, so a key made of bytes never garbles the message.
pub(crate) fn key_text(key: &[u8]) -> String {
    if !key.is_empty() && key.iter().all(|byte| (0x20..0x7f).contains(byte)) {
        String::from_utf8_lossy(key).into_owned()
    } else {
        format!("0x{}", hex(key))
    }
}
