//! The driver's tests: the collection through [`Store`] and [`Collection`] on tokio, over storages that
//! record, fail or hold their batches.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc as gate;

use super::*;
use crate::collection::Removal;
use crate::entry::{Check, Stamp};
use crate::policy::Policy;
use crate::signer::KeySigner;
use crate::storage::{Batch, Loaded, MemoryStorage};
use crate::testing::{signed, throwaway};

/// The collection of the tests.
const ID: [u8; 32] = [0xd0; 32];

/// The time the tests' copies take as now.
const NOW: u64 = 1_800_000_000_000_000;

/// A clock stopped at [`NOW`].
struct Stopped;

impl Clock for Stopped {
    /// Always [`NOW`].
    fn now(&self) -> Option<u64> {
        Some(NOW)
    }
}

/// A storage in memory that records its batches, fails them while told to, and — when it has a gate —
/// stores each only once the test lets it.
struct Recording {
    inner: MemoryStorage,
    batches: Arc<Mutex<Vec<Batch>>>,
    fail: Arc<AtomicBool>,
    gate: Option<gate::Receiver<()>>,
}

impl Storage for Recording {
    /// Loads from memory.
    fn load(&mut self, collection: &[u8; 32]) -> Result<Loaded, StorageError> {
        self.inner.load(collection)
    }

    /// Waits at the gate, then records the batch and stores it, or fails it.
    fn store(&mut self, batch: Batch) -> Result<(), StorageError> {
        if let Some(gate) = &self.gate {
            gate.recv().map_err(|error| StorageError::failed(StorageOperation::Store, Some(batch.collection), error))?;
        }
        if self.fail.load(Ordering::SeqCst) {
            return Err(StorageError::failed(StorageOperation::Store, Some(batch.collection), "the card is full"));
        }
        self.batches.lock().unwrap().push(batch.clone());
        self.inner.store(batch)
    }
}

/// A storage that records, the record and the switch that fails it.
fn recording() -> (Recording, Arc<Mutex<Vec<Batch>>>, Arc<AtomicBool>) {
    let batches = Arc::new(Mutex::new(Vec::new()));
    let fail = Arc::new(AtomicBool::new(false));
    (Recording { inner: MemoryStorage::new(), batches: batches.clone(), fail: fail.clone(), gate: None }, batches, fail)
}

/// A configuration whose signer is the throwaway key `byte`, every author allowed.
fn writable(byte: u8) -> Config {
    let mut config = Config::new(ID);
    config.signer = Some(Box::new(KeySigner::new(&[byte; 32])));
    config.policy = Box::new(Policy::Function(Box::new(|_, _| Ok(()))));
    config
}

/// An entry of the tests' collection by the throwaway key `byte`.
fn by(byte: u8, key: &[u8], time: u64, value: &[u8]) -> Vec<u8> {
    signed(&throwaway(byte), ID, key, Stamp { time, counter: 0 }, value).encoded().to_vec()
}

/// Write, read, list, count and remove through the handle; the same collection refused a second time
/// while open, and opened again once every handle is gone (002 FR-001, FR-005 to FR-007, FR-011).
#[tokio::test]
async fn a_device_writes_and_reads_its_own_settings() {
    let store = Store::open(MemoryStorage::new(), Stopped).await.unwrap();
    let collection = store.collection(writable(1)).await.unwrap();
    assert!(matches!(store.collection(writable(1)).await, Err(OpenError::AlreadyOpen { .. })));
    let written = collection.write(b"net/mtu", b"1280").await.unwrap();
    assert_eq!(written.stamp(), Stamp { time: NOW, counter: 0 });
    assert_eq!(collection.read(b"net/mtu").await.unwrap(), Some(written.clone()));
    collection.write(b"net/dns", b"::1").await.unwrap();
    let again = collection.write(b"net/mtu", b"1400").await.unwrap();
    assert_eq!(again.stamp(), Stamp { time: NOW, counter: 2 }, "a stopped clock still moves the stamp on");
    assert_eq!(collection.count().await.unwrap(), 2);
    assert_eq!(collection.list(b"net/", None).await.unwrap().entries.len(), 2);
    let dns = collection.read(b"net/dns").await.unwrap().unwrap();
    assert_eq!(collection.remove(b"net/dns").await.unwrap(), Removed::Taken(dns));
    assert_eq!(collection.read(b"net/dns").await.unwrap(), None);
    let mut config = Config::new(ID);
    config.max_entries = 0;
    assert!(matches!(store.collection(config).await, Err(OpenError::Config { option: "max_entries", .. })));
    drop(collection);
    let reopened = loop {
        match store.collection(writable(1)).await {
            Ok(collection) => break collection,
            Err(OpenError::AlreadyOpen { .. }) => tokio::task::yield_now().await,
            Err(error) => panic!("{error}"),
        }
    };
    assert_eq!(reopened.read(b"net/mtu").await.unwrap(), Some(again));
}

/// A storage that fails a batch leaves the collection as before: the write fails with the cause, and
/// nothing is published or readable; the next batch is stored (`specs/003-storage` FR-002).
#[tokio::test]
async fn a_failed_batch_changes_nothing() {
    let (storage, _, fail) = recording();
    let store = Store::open(storage, Stopped).await.unwrap();
    let collection = store.collection(writable(2)).await.unwrap();
    let mut events = collection.subscribe().await.unwrap();
    fail.store(true, Ordering::SeqCst);
    match collection.write(b"k", b"v").await {
        Err(WriteError::Storage { source, .. }) => assert!(source.to_string().contains("the card is full")),
        other => panic!("expected the storage's failure, got {other:?}"),
    }
    assert!(matches!(collection.apply(&by(3, b"j", NOW, b"v")).await, Verdict::Failed { .. }));
    assert_eq!(collection.read(b"k").await.unwrap(), None);
    fail.store(false, Ordering::SeqCst);
    let kept = collection.write(b"k", b"v").await.unwrap();
    assert_eq!(events.next().await, Some(Event::Kept { entry: kept, replaced: None }), "nothing of the failed batch was published");
}

/// The changes that arrive while a batch is in flight are stored together in the next.
#[tokio::test]
async fn changes_gather_while_a_batch_is_in_flight() {
    let (mut storage, batches, _) = recording();
    let (open, gate) = gate::channel();
    storage.gate = Some(gate);
    let store = Store::open(storage, Stopped).await.unwrap();
    let mut config = Config::new(ID);
    config.policy = Box::new(Policy::Function(Box::new(|_, _| Ok(()))));
    let collection = store.collection(config).await.unwrap();
    let entries: Vec<_> = (0..4u8).map(|n| by(4, &[b'k', n], NOW, b"v")).collect();
    let release = async {
        collection.count().await.unwrap();
        open.send(()).unwrap();
        open.send(()).unwrap();
    };
    let (a, b, c, d, ()) = tokio::join!(
        collection.apply(&entries[0]),
        collection.apply(&entries[1]),
        collection.apply(&entries[2]),
        collection.apply(&entries[3]),
        release
    );
    for verdict in [a, b, c, d] {
        assert!(matches!(verdict, Verdict::Kept { .. }), "{verdict:?}");
    }
    let sizes: Vec<_> = batches.lock().unwrap().iter().map(|batch| batch.keep.len()).collect();
    assert_eq!(sizes, vec![1, 3]);
}

/// A subscriber sees every held entry first, then each change in the order the copy made it; one that
/// falls behind is ended, saying why (002 FR-013, research R8).
#[tokio::test]
async fn a_subscriber_sees_every_change_in_order() {
    let store = Store::open(MemoryStorage::new(), Stopped).await.unwrap();
    let collection = store.collection(writable(5)).await.unwrap();
    let mut config = Config::new([0xd1; 32]);
    config.policy = Box::new(Policy::Function(Box::new(|_, _| Ok(()))));
    let many = store.collection(config).await.unwrap();
    for n in 0..4_096u32 {
        let entry = signed(&throwaway(6), [0xd1; 32], &n.to_be_bytes(), Stamp { time: NOW, counter: 0 }, b"v");
        assert!(matches!(many.apply(entry.encoded()).await, Verdict::Kept { .. }));
    }
    let mut events = many.subscribe().await.unwrap();
    let mut held = 0;
    while let Some(Event::Held(_)) = events.next().await {
        held += 1;
        if held == 4_096 {
            break;
        }
    }
    assert_eq!(held, 4_096);
    let a = collection.write(b"a", b"1").await.unwrap();
    let mut events = collection.subscribe().await.unwrap();
    let b = collection.write(b"a", b"2").await.unwrap();
    collection.remove(b"a").await.unwrap();
    let foreign = signed(&throwaway(7), [1; 32], b"x", Stamp::default(), b"v");
    collection.apply(foreign.encoded()).await;
    let one = by(8, b"lie", NOW, b"a");
    let two = by(8, b"lie", NOW, b"b");
    collection.apply(&one).await;
    collection.apply(&two).await;
    assert_eq!(events.next().await, Some(Event::Held(a.clone())));
    assert_eq!(events.next().await, Some(Event::Kept { entry: b.clone(), replaced: Some(a) }));
    assert_eq!(events.next().await, Some(Event::Removed { key: b"a".to_vec(), entry: b, why: Removal::Asked }));
    assert!(matches!(events.next().await, Some(Event::Refused { check: Check::Collection, .. })));
    assert!(matches!(events.next().await, Some(Event::Kept { .. })));
    assert!(matches!(events.next().await, Some(Event::Removed { why: Removal::Refused { check: Check::Equivocation, .. }, .. })));
    assert!(matches!(events.next().await, Some(Event::Equivocation(_))));
    assert!(matches!(events.next().await, Some(Event::Refused { check: Check::Equivocation, .. })));
    drop(events);
    let mut behind = collection.subscribe().await.unwrap();
    for n in 0..1_100u32 {
        collection.write(&n.to_be_bytes(), b"v").await.unwrap();
    }
    let mut kept = 0;
    let why = loop {
        match behind.next().await {
            Some(Event::Kept { .. }) => kept += 1,
            Some(Event::Ended { why }) => break why,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(kept, SUBSCRIBER_QUEUE);
    assert!(why.contains("fell behind"), "{why}");
    assert_eq!(behind.next().await, None);
    let mut last = many.subscribe().await.unwrap();
    drop((collection, many));
    let mut ended = None;
    while let Some(event) = last.next().await {
        if let Event::Ended { why } = event {
            ended = Some(why);
        }
    }
    assert_eq!(ended.as_deref(), Some(STOPPED));
}

/// Judging through the handle changes nothing; a new judgement through it takes out what the policy now
/// refuses (002 FR-009, FR-010).
#[tokio::test]
async fn judging_through_the_handle() {
    let banned = Arc::new(AtomicBool::new(false));
    let flag = banned.clone();
    let liar = throwaway(9).public();
    let mut config = Config::new(ID);
    config.policy = Box::new(Policy::Function(Box::new(move |author, _| {
        if flag.load(Ordering::SeqCst) && author == &liar { Err(crate::policy::Refusal::new("banned")) } else { Ok(()) }
    })));
    let store = Store::open(MemoryStorage::new(), Stopped).await.unwrap();
    let collection = store.collection(config).await.unwrap();
    let entry = by(9, b"k", NOW, b"v");
    assert!(matches!(collection.judge(&entry).await, Verdict::Kept { .. }));
    assert_eq!(collection.count().await.unwrap(), 0, "judging keeps nothing");
    assert!(matches!(collection.apply(&entry).await, Verdict::Kept { .. }));
    banned.store(true, Ordering::SeqCst);
    assert_eq!(collection.judge_again().await.unwrap().len(), 1);
    assert_eq!(collection.count().await.unwrap(), 0);
}
