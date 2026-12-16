//! One suite of behaviour for every storage (003 FR-001; 003 SC-005): the in-memory storage, the
//! on-disk storage and a storage written here, over a map, each held to the same answers.

use std::collections::BTreeMap;

use merkv::{Batch, DiskStorage, Loaded, MemoryStorage, Stamp, Storage, StorageError};

/// One collection of the map storage: its entries by key, its proofs by number, its clock.
type Kept = (BTreeMap<Vec<u8>, Vec<u8>>, BTreeMap<u64, [Vec<u8>; 2]>, Stamp);

/// A storage written in the tests: every collection a map of keys, a map of proofs and a clock.
#[derive(Default)]
struct MapStorage {
    collections: BTreeMap<[u8; 32], Kept>,
}

impl Storage for MapStorage {
    /// Hands the collection back in the order of its keys and of its proofs' numbers.
    fn load(&mut self, collection: &[u8; 32]) -> Result<Loaded, StorageError> {
        let Some((entries, proofs, clock)) = self.collections.get(collection) else {
            return Ok(Loaded::default());
        };
        Ok(Loaded {
            entries: entries.iter().map(|(key, entry)| (key.clone(), entry.clone())).collect(),
            proofs: proofs.iter().map(|(number, proof)| (*number, proof.clone())).collect(),
            clock: *clock,
        })
    }

    /// Applies the batch whole.
    fn store(&mut self, batch: Batch) -> Result<(), StorageError> {
        let (entries, proofs, clock) = self.collections.entry(batch.collection).or_default();
        for key in batch.drop {
            entries.remove(&key);
        }
        entries.extend(batch.keep);
        for number in batch.proofs_drop {
            proofs.remove(&number);
        }
        proofs.extend(batch.proofs_add);
        *clock = batch.clock;
        Ok(())
    }
}

/// A batch of collection `collection` with the clock at `time`.
fn batch(collection: [u8; 32], time: u64) -> Batch {
    Batch { collection, keep: vec![], drop: vec![], proofs_add: vec![], proofs_drop: vec![], clock: Stamp { time, counter: 1 } }
}

/// The suite: a new collection loads empty; batches keep, replace and drop entries, add and drop
/// proofs and write the clock; collections stay apart; what loads is in the order of keys and numbers.
fn behaves(storage: &mut dyn Storage) {
    let a = [0xa0; 32];
    let b = [0xb0; 32];
    assert_eq!(storage.load(&a).unwrap(), Loaded::default(), "a new collection loads empty");
    let mut first = batch(a, 10);
    first.keep = vec![(b"k2".to_vec(), vec![2]), (b"k1".to_vec(), vec![1]), (b"k3".to_vec(), vec![3])];
    first.proofs_add = vec![(7, [vec![7], vec![8]]), (3, [vec![3], vec![4]])];
    storage.store(first).unwrap();
    let loaded = storage.load(&a).unwrap();
    assert_eq!(loaded.entries, vec![(b"k1".to_vec(), vec![1]), (b"k2".to_vec(), vec![2]), (b"k3".to_vec(), vec![3])]);
    assert_eq!(loaded.proofs, vec![(3, [vec![3], vec![4]]), (7, [vec![7], vec![8]])]);
    assert_eq!(loaded.clock, Stamp { time: 10, counter: 1 });
    let mut second = batch(a, 20);
    second.keep = vec![(b"k1".to_vec(), vec![9])];
    second.drop = vec![b"k2".to_vec(), b"absent".to_vec()];
    second.proofs_drop = vec![3, 99];
    storage.store(second).unwrap();
    let loaded = storage.load(&a).unwrap();
    assert_eq!(loaded.entries, vec![(b"k1".to_vec(), vec![9]), (b"k3".to_vec(), vec![3])]);
    assert_eq!(loaded.proofs, vec![(7, [vec![7], vec![8]])]);
    assert_eq!(loaded.clock, Stamp { time: 20, counter: 1 });
    let mut emptied = batch(a, 30);
    emptied.drop = vec![b"k1".to_vec(), b"k3".to_vec()];
    storage.store(emptied).unwrap();
    let loaded = storage.load(&a).unwrap();
    assert!(loaded.entries.is_empty());
    assert_eq!(loaded.clock, Stamp { time: 30, counter: 1 }, "the clock stays after the entries are gone");
    assert_eq!(storage.load(&b).unwrap(), Loaded::default(), "collections stay apart");
    let mut other = batch(b, 5);
    other.keep = vec![(vec![0xff, 0x00], vec![1]), (vec![0x00], vec![2])];
    storage.store(other).unwrap();
    assert_eq!(storage.load(&b).unwrap().entries, vec![(vec![0x00], vec![2]), (vec![0xff, 0x00], vec![1])], "keys in the order of their bytes");
    assert_eq!(storage.load(&a).unwrap().clock, Stamp { time: 30, counter: 1 });
}

/// The in-memory storage passes the suite.
#[test]
fn the_storage_in_memory() {
    behaves(&mut MemoryStorage::new());
}

/// The on-disk storage passes the suite, and gives back the same after it is opened again.
#[test]
fn the_storage_on_disk() {
    let folder = std::env::temp_dir().join(format!("merkv-storages-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("suite.redb");
    let _ = std::fs::remove_file(&path);
    let mut storage = DiskStorage::open(&path).unwrap();
    behaves(&mut storage);
    let before = (storage.load(&[0xa0; 32]).unwrap(), storage.load(&[0xb0; 32]).unwrap());
    drop(storage);
    let mut storage = DiskStorage::open(&path).unwrap();
    assert_eq!((storage.load(&[0xa0; 32]).unwrap(), storage.load(&[0xb0; 32]).unwrap()), before);
    drop(storage);
    let _ = std::fs::remove_file(&path);
}

/// A storage written by an application, over a map, passes the same suite.
#[test]
fn a_storage_of_the_application() {
    behaves(&mut MapStorage::default());
}
