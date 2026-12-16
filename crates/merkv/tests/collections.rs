//! Collections on the on-disk storage, through the public interface alone: restarts, damage found on
//! opening, an equivocation kept across a restart, and the figures of the success criteria — timed only
//! in the release profile, where they mean something.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use merkv::collection::OpenError;
use merkv::{
    Batch, Check, Clock, Config, DiskStorage, Entry, KeySigner, MemoryStorage, Policy, Stamp, Storage, StorageError, Store, Verdict,
};

/// The collection of the tests.
const ID: [u8; 32] = [0xe0; 32];

/// The time the tests' copies take as now.
const NOW: u64 = 1_800_000_000_000_000;

/// A clock stopped at a time, or one with no time at all.
struct Fixed(Option<u64>);

impl Clock for Fixed {
    /// The time it was stopped at.
    fn now(&self) -> Option<u64> {
        self.0
    }
}

/// A file of the tests, in a folder of their own, removed first if a run before left it.
fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("merkv-collections-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    let _ = std::fs::remove_file(&path);
    path
}

/// A configuration of collection `id` whose signer is the throwaway key `byte`, every author allowed.
fn config(id: [u8; 32], byte: Option<u8>) -> Config {
    let mut config = Config::new(id);
    config.signer = byte.map(|byte| Box::new(KeySigner::new(&[byte; 32])) as Box<dyn merkv::Signer>);
    config.policy = Box::new(Policy::Function(Box::new(|_, _| Ok(()))));
    config
}

/// `count` entries of collection `id` by the throwaway key `byte`, written on a copy in memory: the
/// entries another copy sends.
async fn from_elsewhere(id: [u8; 32], byte: u8, count: u32) -> Vec<Entry> {
    let store = Store::open(MemoryStorage::new(), Fixed(Some(NOW))).await.unwrap();
    let collection = store.collection(config(id, Some(byte))).await.unwrap();
    let mut entries = Vec::with_capacity(count as usize);
    for n in 0..count {
        entries.push(collection.write(format!("key/{n:05}").as_bytes(), &n.to_be_bytes()).await.unwrap());
    }
    entries
}

/// Applies every entry at once, so that they gather into batches as a burst from elsewhere does.
async fn apply_all(collection: &merkv::Collection, entries: &[Entry]) -> Vec<Verdict> {
    let mut tasks = Vec::with_capacity(entries.len());
    for entry in entries {
        let (collection, bytes) = (collection.clone(), entry.encoded().to_vec());
        tasks.push(tokio::spawn(async move { collection.apply(&bytes).await }));
    }
    let mut verdicts = Vec::with_capacity(tasks.len());
    for task in tasks {
        verdicts.push(task.await.unwrap());
    }
    verdicts
}

/// Whether the figures mean something: only an optimised build is timed.
fn timed() -> bool {
    !cfg!(debug_assertions)
}

/// A hundred keys written, the store closed and opened again: every entry read back identical, and the
/// copy's clock restored, so a writer with no clock still stamps above; a second storage on the open
/// file refused (003 FR-002, FR-006; 003 SC-001; 001 SC-002).
#[tokio::test]
async fn what_was_written_survives_a_restart() {
    let path = scratch("restart.redb");
    let store = Store::open(DiskStorage::open(&path).unwrap(), Fixed(Some(NOW))).await.unwrap();
    let collection = store.collection(config(ID, Some(1))).await.unwrap();
    let mut written = Vec::new();
    for n in 0..100u32 {
        written.push(collection.write(format!("key/{n:03}").as_bytes(), &n.to_be_bytes()).await.unwrap());
    }
    assert!(matches!(DiskStorage::open(&path), Err(StorageError::InUse { .. })), "a second storage on the open file is refused");
    drop(collection);
    store.close().await;
    let store = Store::open(DiskStorage::open(&path).unwrap(), Fixed(None)).await.unwrap();
    let collection = store.collection(config(ID, Some(1))).await.unwrap();
    for entry in &written {
        assert_eq!(collection.read(entry.key()).await.unwrap().as_ref(), Some(entry));
    }
    let latest = written.iter().map(Entry::stamp).max().unwrap();
    let after = collection.write(b"key/000", b"again").await.unwrap();
    assert!(after.stamp() > latest, "the copy's clock came back with the entries");
    collection.remove(b"key/000").await.unwrap();
    drop(collection);
    store.close().await;
    let store = Store::open(DiskStorage::open(&path).unwrap(), Fixed(None)).await.unwrap();
    let collection = store.collection(config(ID, Some(1))).await.unwrap();
    let rewritten = collection.write(b"key/000", b"once more").await.unwrap();
    assert!(rewritten.stamp() > after.stamp(), "the clock survives a hard removal and a restart");
    drop(collection);
    store.close().await;
    let _ = std::fs::remove_file(&path);
}

/// A byte flipped inside a stored entry, and an entry of another collection stored in this one's table,
/// each stop the opening, naming the key (003 FR-004; 003 SC-003).
#[tokio::test]
async fn a_damaged_entry_stops_the_opening() {
    let path = scratch("damage.redb");
    let good = from_elsewhere(ID, 2, 3).await;
    let foreign = from_elsewhere([0xe1; 32], 2, 1).await;
    let mut flipped = good[1].encoded().to_vec();
    let middle = flipped.len() / 2;
    flipped[middle] ^= 0x04;
    let cases = [(good[1].key().to_vec(), flipped), (b"intruder".to_vec(), foreign[0].encoded().to_vec())];
    for (key, bytes) in cases {
        let _ = std::fs::remove_file(&path);
        let mut storage = DiskStorage::open(&path).unwrap();
        let mut keep: Vec<_> = good.iter().map(|entry| (entry.key().to_vec(), entry.encoded().to_vec())).collect();
        keep.retain(|(held, _)| held != &key);
        keep.push((key.clone(), bytes));
        storage.store(Batch { collection: ID, keep, drop: vec![], proofs_add: vec![], proofs_drop: vec![], clock: Stamp::default() }).unwrap();
        let store = Store::open(storage, Fixed(Some(NOW))).await.unwrap();
        match store.collection(config(ID, None)).await {
            Err(OpenError::Damaged { key: named, .. }) => assert_eq!(named, key),
            Err(error) => panic!("expected the damage named, got {error}"),
            Ok(_) => panic!("a damaged entry was opened"),
        }
        store.close().await;
    }
    let _ = std::fs::remove_file(&path);
}

/// An author's two entries with the same stamp: neither is kept, and the proof is kept across a
/// restart, refusing a later entry of that author for that key not stamped above it (001 FR-011;
/// 001 SC-005).
#[tokio::test]
async fn an_equivocation_is_remembered_across_a_restart() {
    let path = scratch("equivocation.redb");
    let mut pair = Vec::new();
    for value in [b"600", b"620"] {
        let liar = Store::open(MemoryStorage::new(), Fixed(Some(NOW))).await.unwrap();
        let collection = liar.collection(config(ID, Some(3))).await.unwrap();
        pair.push(collection.write(b"price", value).await.unwrap());
    }
    assert_eq!(pair[0].stamp(), pair[1].stamp());
    let store = Store::open(DiskStorage::open(&path).unwrap(), Fixed(Some(NOW))).await.unwrap();
    let collection = store.collection(config(ID, None)).await.unwrap();
    assert!(matches!(collection.apply(pair[0].encoded()).await, Verdict::Kept { .. }));
    assert!(matches!(collection.apply(pair[1].encoded()).await, Verdict::Refused { check: Check::Equivocation, .. }));
    assert_eq!(collection.read(b"price").await.unwrap(), None);
    drop(collection);
    store.close().await;
    let store = Store::open(DiskStorage::open(&path).unwrap(), Fixed(Some(NOW))).await.unwrap();
    let collection = store.collection(config(ID, None)).await.unwrap();
    assert!(matches!(collection.apply(pair[0].encoded()).await, Verdict::Refused { check: Check::Equivocation, .. }));
    drop(collection);
    store.close().await;
    let _ = std::fs::remove_file(&path);
}

/// The figures: a write and a read in memory under 1 ms (002 SC-001); 4 096 entries from elsewhere
/// applied on disk under 2 s (002 SC-004); 4 096 entries opened from disk, every one checked, under
/// 2 s (003 SC-004). Printed always, held to their bounds in the release profile.
#[tokio::test]
async fn the_figures_of_the_success_criteria() {
    let store = Store::open(MemoryStorage::new(), Fixed(Some(NOW))).await.unwrap();
    let collection = store.collection(config(ID, Some(4))).await.unwrap();
    let rounds = 1_000u32;
    let started = Instant::now();
    for n in 0..rounds {
        let key = format!("net/{n}");
        collection.write(key.as_bytes(), b"1280").await.unwrap();
        collection.read(key.as_bytes()).await.unwrap().unwrap();
    }
    let write_read = started.elapsed() / rounds;
    let entries = from_elsewhere(ID, 5, 4_096).await;
    let path = scratch("figures.redb");
    let store = Store::open(DiskStorage::open(&path).unwrap(), Fixed(Some(NOW))).await.unwrap();
    let collection = store.collection(config(ID, None)).await.unwrap();
    let started = Instant::now();
    let verdicts = apply_all(&collection, &entries).await;
    let applied = started.elapsed();
    assert!(verdicts.iter().all(|verdict| matches!(verdict, Verdict::Kept { .. })));
    drop(collection);
    store.close().await;
    let store = Store::open(DiskStorage::open(&path).unwrap(), Fixed(Some(NOW))).await.unwrap();
    let started = Instant::now();
    let collection = store.collection(config(ID, None)).await.unwrap();
    let opened = started.elapsed();
    assert_eq!(collection.count().await.unwrap(), 4_096);
    println!("figures: a write and a read {write_read:?}; 4 096 entries applied on disk {applied:?}; 4 096 opened {opened:?}");
    if timed() {
        assert!(write_read < Duration::from_millis(1), "002 SC-001: {write_read:?}");
        assert!(applied < Duration::from_secs(2), "002 SC-004: {applied:?}");
        assert!(opened < Duration::from_secs(2), "003 SC-004: {opened:?}");
    }
    drop(collection);
    store.close().await;
    let _ = std::fs::remove_file(&path);
}
