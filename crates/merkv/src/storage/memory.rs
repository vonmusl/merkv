//! The in-memory storage (`specs/003-storage` FR-005): keeps what it is given for as long as the
//! program runs, and nothing after. It never fails. Entries are kept as they are, signed but not
//! secret (FR-007): whoever reads the program's memory reads them.

use std::collections::{BTreeMap, HashMap};

use super::{Batch, Loaded, Storage, StorageError};
use crate::entry::Stamp;

/// What the in-memory storage keeps of one collection.
#[derive(Debug, Default, Clone)]
struct Kept {
    entries: BTreeMap<Vec<u8>, Vec<u8>>,
    proofs: BTreeMap<u64, [Vec<u8>; 2]>,
    clock: Stamp,
}

/// A storage in memory: every collection's entries, proofs and clock, gone when the program ends.
#[derive(Debug, Default, Clone)]
pub struct MemoryStorage {
    collections: HashMap<[u8; 32], Kept>,
}

impl MemoryStorage {
    /// An empty storage.
    pub fn new() -> MemoryStorage {
        MemoryStorage::default()
    }
}

impl Storage for MemoryStorage {
    /// Hands back what the storage keeps of the collection.
    fn load(&mut self, collection: &[u8; 32]) -> Result<Loaded, StorageError> {
        let Some(kept) = self.collections.get(collection) else {
            return Ok(Loaded::default());
        };
        Ok(Loaded {
            entries: kept.entries.iter().map(|(key, entry)| (key.clone(), entry.clone())).collect(),
            proofs: kept.proofs.iter().map(|(number, proof)| (*number, proof.clone())).collect(),
            clock: kept.clock,
        })
    }

    /// Applies the batch to the collection's maps, all of it at once.
    fn store(&mut self, batch: Batch) -> Result<(), StorageError> {
        let kept = self.collections.entry(batch.collection).or_default();
        for key in batch.drop {
            kept.entries.remove(&key);
        }
        kept.entries.extend(batch.keep);
        for number in batch.proofs_drop {
            kept.proofs.remove(&number);
        }
        kept.proofs.extend(batch.proofs_add);
        kept.clock = batch.clock;
        Ok(())
    }
}
