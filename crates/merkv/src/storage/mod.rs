//! The storage interface (`specs/003-storage` FR-001, FR-008): what keeps a collection across restarts.
//! A storage loads everything a collection keeps when it opens, and stores one batch at a time,
//! atomically, returning only once the batch is durable. merkv's core does no input or output of its
//! own: it hands batches to a storage and waits for the answer.
//!
//! merkv ships two storages: [`MemoryStorage`], which keeps what it is given while the program runs,
//! and, with the feature `disk`, [`disk::DiskStorage`], one redb file per copy. Both store entries as
//! they are — readable by whoever reads the storage; secrecy at rest is the application's or the
//! medium's (FR-007).

#[cfg(feature = "disk")]
pub mod disk;
mod memory;

use std::fmt;

pub use memory::MemoryStorage;

use crate::entry::Stamp;
use crate::{key_text, short};

/// What one change of a collection asks the storage to do, all or nothing (FR-001): the entries to
/// keep, the keys to drop, the proofs of equivocation to add and drop, and the copy's clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    /// The collection the batch belongs to.
    pub collection: [u8; 32],
    /// The entries to keep, each as its key and its canonical encoding, replacing what the key held.
    pub keep: Vec<(Vec<u8>, Vec<u8>)>,
    /// The keys to drop: what a hard removal or a new judgement took out.
    pub drop: Vec<Vec<u8>>,
    /// The proofs to add, each as its number and its two entries' encodings.
    pub proofs_add: Vec<(u64, [Vec<u8>; 2])>,
    /// The numbers of the proofs to drop.
    pub proofs_drop: Vec<u64>,
    /// The copy's clock after the batch: kept on after the entries are gone.
    pub clock: Stamp,
}

/// Everything a storage keeps of a collection, as it hands it back when the collection opens; empty
/// for a collection it has never stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    /// Every entry, as its key and its encoding, in the order of the keys.
    pub entries: Vec<(Vec<u8>, Vec<u8>)>,
    /// Every proof, as its number and its two entries' encodings, in the order of the numbers.
    pub proofs: Vec<(u64, [Vec<u8>; 2])>,
    /// The copy's clock.
    pub clock: Stamp,
}

/// What keeps collections across restarts. merkv calls it from one thread, one call at a time.
pub trait Storage: Send + 'static {
    /// Everything the storage keeps of `collection`, or nothing for a new one.
    fn load(&mut self, collection: &[u8; 32]) -> Result<Loaded, StorageError>;

    /// Stores `batch` atomically, returning only once it is durable: after a crash it is there whole,
    /// or — when this returned an error — whole or absent.
    fn store(&mut self, batch: Batch) -> Result<(), StorageError>;
}

/// The operation of a storage that failed (FR-008).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageOperation {
    /// Opening the storage.
    Open,
    /// Loading a collection.
    Load,
    /// Storing a batch.
    Store,
    /// Closing the storage.
    Close,
}

impl fmt::Display for StorageOperation {
    /// Names the operation in lowercase, as the error's sentence needs it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            StorageOperation::Open => "opening",
            StorageOperation::Load => "loading",
            StorageOperation::Store => "storing",
            StorageOperation::Close => "closing",
        };
        f.write_str(name)
    }
}

/// A failure of a storage (FR-008): the operation, the collection and the key where they are known,
/// and the cause, the storage's own error carried as its source.
#[derive(Debug)]
pub enum StorageError {
    /// The storage failed, and said why.
    Failed {
        operation: StorageOperation,
        collection: Option<[u8; 32]>,
        key: Option<Vec<u8>>,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// The storage's engine panicked: the file is damaged, or the engine broken; it is not used again.
    Damaged { operation: StorageOperation, collection: Option<[u8; 32]>, message: String },
    /// A file whose format version merkv does not know.
    Format { found: u32, expected: u32 },
    /// A file another program, or another storage of this one, has open.
    InUse { path: String },
}

impl StorageError {
    /// The failure of `operation` on `collection`, with the storage's own error.
    pub fn failed(
        operation: StorageOperation,
        collection: Option<[u8; 32]>,
        source: impl Into<Box<dyn std::error::Error + Send + Sync>>,
    ) -> StorageError {
        StorageError::Failed { operation, collection, key: None, source: source.into() }
    }
}

impl fmt::Display for StorageError {
    /// Says what failed, on what, and why.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StorageError::Failed { operation, collection, key, source } => {
                write!(f, "{operation} the storage")?;
                if let Some(collection) = collection {
                    write!(f, " for collection {}", short(collection))?;
                }
                if let Some(key) = key {
                    write!(f, " at key {}", key_text(key))?;
                }
                write!(f, " failed: {source}")
            }
            StorageError::Damaged { operation, collection, message } => {
                write!(f, "{operation} the storage")?;
                if let Some(collection) = collection {
                    write!(f, " for collection {}", short(collection))?;
                }
                write!(f, " failed: its engine panicked, so the file is taken as damaged: {message}")
            }
            StorageError::Format { found, expected } => {
                write!(f, "opening the storage failed: its format version is {found}, and merkv knows only {expected}")
            }
            StorageError::InUse { path } => write!(f, "opening the storage failed: {path} is open in another program"),
        }
    }
}

impl std::error::Error for StorageError {
    /// The storage's own error, when it gave one.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StorageError::Failed { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}
