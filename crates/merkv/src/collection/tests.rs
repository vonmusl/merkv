//! The core's tests: a harness drives it by hand over the in-memory storage, holding batches in flight,
//! confirming or failing them, so that every path of a change is seen.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::crypto::Secret;
use crate::policy::{Grant, Refusal};
use crate::signer::KeySigner;
use crate::storage::{MemoryStorage, Storage};
use crate::testing::{signed, throwaway};

/// The collection of the tests.
const ID: [u8; 32] = [0xc0; 32];

/// An hour, in microseconds.
const HOUR: u64 = 3_600_000_000;

/// The time the tests' copies take as now.
const NOW: u64 = 1_800_000_000_000_000;

/// A signer that fails, for the write that must release nothing.
struct Broken;

impl Signer for Broken {
    /// A key that verifies nothing this signer makes.
    fn public_key(&self) -> [u8; 32] {
        throwaway(1).public()
    }

    /// Fails.
    fn sign(&self, _: &[u8]) -> Result<[u8; 64], SignerError> {
        Err(SignerError { key: self.public_key(), reason: "the token is unplugged".into() })
    }
}

/// A core, its storage and signer, and what it answered and published.
struct Harness {
    core: Core,
    signer: Option<Box<dyn Signer>>,
    storage: MemoryStorage,
    replies: BTreeMap<Ticket, Reply>,
    events: Vec<Event>,
    batches: Vec<Batch>,
    held: Option<Batch>,
    hold: bool,
    ticket: Ticket,
}

impl Harness {
    /// The harness of `config` over `storage`.
    fn over(config: Config, mut storage: MemoryStorage) -> Harness {
        let loaded = storage.load(&config.id).unwrap();
        let (core, signer) = Core::open(config, loaded).unwrap();
        let mut harness = Harness { core, signer, storage, replies: BTreeMap::new(), events: Vec::new(), batches: Vec::new(), held: None, hold: false, ticket: 0 };
        harness.pump();
        harness
    }

    /// The harness of `config` over a new storage.
    fn new(config: Config) -> Harness {
        Harness::over(config, MemoryStorage::new())
    }

    /// Carries out what the core asks until it asks nothing: batches stored at once unless held,
    /// signatures made, replies and events kept.
    fn pump(&mut self) {
        loop {
            let outputs = self.core.outputs();
            if outputs.is_empty() {
                return;
            }
            for output in outputs {
                match output {
                    Output::Store(batch) if self.hold => self.held = Some(batch),
                    Output::Store(batch) => {
                        self.batches.push(batch.clone());
                        let result = self.storage.store(batch);
                        self.core.stored(result);
                    }
                    Output::Sign { ticket, message } => {
                        let signature = self.signer.as_ref().unwrap().sign(&message);
                        self.core.signed(ticket, signature);
                    }
                    Output::Reply { ticket, reply } => {
                        self.replies.insert(ticket, reply);
                    }
                    Output::Publish(event) => self.events.push(event),
                }
            }
        }
    }

    /// The batch held in flight, confirmed.
    fn confirm(&mut self) {
        let batch = self.held.take().expect("a batch in flight");
        self.batches.push(batch.clone());
        let result = self.storage.store(batch);
        self.core.stored(result);
        self.pump();
    }

    /// The batch held in flight, failed by the storage.
    fn fail(&mut self) {
        self.held.take().expect("a batch in flight");
        let error = StorageError::failed(crate::storage::StorageOperation::Store, Some(ID), "the card is full");
        self.core.stored(Err(error));
        self.pump();
    }

    /// The next ticket.
    fn next(&mut self) -> Ticket {
        self.ticket += 1;
        self.ticket
    }

    /// Writes, and gives the reply when there is one yet.
    fn write(&mut self, key: &[u8], value: &[u8], now: Option<u64>) -> Option<Result<Entry, WriteError>> {
        let ticket = self.next();
        self.core.write(ticket, key, value, now);
        self.pump();
        match self.replies.remove(&ticket)? {
            Reply::Written(result) => Some(result),
            other => panic!("a write answered {other:?}"),
        }
    }

    /// Applies, and gives the verdict when there is one yet.
    fn apply(&mut self, bytes: &[u8]) -> Option<Verdict> {
        let ticket = self.next();
        self.core.apply(ticket, bytes, Some(NOW));
        self.pump();
        match self.replies.remove(&ticket)? {
            Reply::Verdict(verdict) => Some(verdict),
            other => panic!("an apply answered {other:?}"),
        }
    }

    /// Removes, and gives the reply when there is one yet.
    fn remove(&mut self, key: &[u8]) -> Option<Result<Removed, RemoveError>> {
        let ticket = self.next();
        self.core.remove(ticket, key);
        self.pump();
        match self.replies.remove(&ticket)? {
            Reply::Removed(result) => Some(result),
            other => panic!("a removal answered {other:?}"),
        }
    }

    /// Judges again, and gives the reply.
    fn judge_again(&mut self) -> Result<Vec<Removed>, JudgeError> {
        let ticket = self.next();
        self.core.judge_again(ticket);
        self.pump();
        match self.replies.remove(&ticket) {
            Some(Reply::Judged(result)) => result,
            other => panic!("a new judgement answered {other:?}"),
        }
    }
}

/// A configuration whose signer is the throwaway key `byte`, every author allowed.
fn writable(byte: u8) -> Config {
    let mut config = Config::new(ID);
    config.signer = Some(Box::new(KeySigner::new(&[byte; 32])));
    config.policy = Box::new(Policy::Function(Box::new(|_, _| Ok(()))));
    config
}

/// A configuration that takes every author's entries and writes none.
fn open_to_all() -> Config {
    let mut config = Config::new(ID);
    config.policy = Box::new(Policy::Function(Box::new(|_, _| Ok(()))));
    config
}

/// An entry of the tests' collection by `secret`.
fn by(secret: &Secret, key: &[u8], time: u64, value: &[u8]) -> Entry {
    signed(secret, ID, key, Stamp { time, counter: 0 }, value)
}

/// Write then read; a page at a time; the count; a removal then absent (002 FR-005 to FR-007, FR-011).
#[test]
fn a_device_writes_and_reads_its_own_settings() {
    let mut config = writable(1);
    config.page = 2;
    let mut h = Harness::new(config);
    let written = h.write(b"net/mtu", b"1280", Some(NOW)).unwrap().unwrap();
    let read = h.core.read(b"net/mtu").unwrap();
    assert_eq!(read, written);
    assert_eq!(read.value(), b"1280");
    assert_eq!(read.author(), &KeySigner::new(&[1; 32]).public_key());
    assert_eq!(read.stamp(), Stamp { time: NOW, counter: 0 });
    for key in [&b"net/dns"[..], b"net/gw", b"net/ip", b"vpn/port"] {
        h.write(key, b"x", Some(NOW)).unwrap().unwrap();
    }
    assert_eq!(h.core.count(), 5);
    let first = h.core.list(b"net/", None).unwrap();
    let keys = |page: &Page| page.entries.iter().map(|entry| entry.key().to_vec()).collect::<Vec<_>>();
    assert_eq!(keys(&first), vec![b"net/dns".to_vec(), b"net/gw".to_vec()]);
    let second = h.core.list(b"net/", first.next.as_deref()).unwrap();
    assert_eq!(keys(&second), vec![b"net/ip".to_vec(), b"net/mtu".to_vec()]);
    assert_eq!(second.next, None);
    assert!(matches!(h.core.list(&[0; 257], None), Err(ReadError::Prefix { size: 257, .. })));
    assert_eq!(h.remove(b"net/mtu").unwrap().unwrap(), Removed::Taken(written.clone()));
    assert_eq!(h.core.read(b"net/mtu"), None);
    assert_eq!(h.remove(b"net/mtu").unwrap().unwrap(), Removed::Nothing);
    assert_eq!(h.apply(written.encoded()), Some(Verdict::Kept { winner: written.clone() }), "a removed entry offered again is taken again");
    assert_eq!(h.remove(b"net/mtu").unwrap().unwrap(), Removed::Taken(written.clone()));
    assert!(h.events.iter().any(|event| matches!(event, Event::Removed { why: Removal::Asked, .. })));
    let rewritten = h.write(b"net/mtu", b"1280", None).unwrap().unwrap();
    assert!(rewritten > written, "a write after a removal still stamps above it");
}

/// A configuration out of its bounds is refused, naming the option, its value and its bound.
#[test]
fn a_configuration_out_of_range_is_refused() {
    type Spoil = fn(&mut Config);
    let cases: [(&str, Spoil); 4] = [
        ("max_entries", |config| config.max_entries = 0),
        ("max_bytes", |config| config.max_bytes = 5 * 1024 * 1024 * 1024),
        ("page", |config| config.page = 4_097),
        ("future_bound", |config| config.future_bound = Duration::from_secs(3_601)),
    ];
    for (name, spoil) in cases {
        let mut config = Config::new(ID);
        spoil(&mut config);
        match Core::open(config, Loaded::default()).map(|(core, _)| core) {
            Err(OpenError::Config { option, .. }) => assert_eq!(option, name),
            other => panic!("{name}: {other:?}"),
        }
    }
}

/// A collection with no signer refuses to write; a key or value outside its bound, the policy and the
/// validator refuse before anything is signed; a failing signer releases nothing and its stamp is
/// never reused.
#[test]
fn a_write_is_checked_before_it_is_signed() {
    let mut h = Harness::new(open_to_all());
    assert!(matches!(h.write(b"k", b"v", None), Some(Err(WriteError::ReadOnly { .. }))));
    let mut h = Harness::new(writable(1));
    assert!(matches!(h.write(b"", b"v", None), Some(Err(WriteError::Entry { .. }))));
    assert!(matches!(h.write(b"k", &[0; MAX_VALUE + 1], None), Some(Err(WriteError::Entry { .. }))));
    let mut config = writable(1);
    config.policy = Box::new(Policy::None);
    let mut h = Harness::new(config);
    assert!(matches!(h.write(b"k", b"v", None), Some(Err(WriteError::Refused { check: Check::Policy, .. }))));
    struct NoEmpty;
    impl Validator for NoEmpty {
        /// Refuses an empty value.
        fn validates(&self, entry: &View<'_>) -> Result<(), Refusal> {
            if entry.value().is_empty() { Err(Refusal::new("empty")) } else { Ok(()) }
        }
    }
    let mut config = writable(1);
    config.validator = Some(Box::new(NoEmpty));
    let mut h = Harness::new(config);
    assert!(matches!(h.write(b"k", b"", None), Some(Err(WriteError::Refused { check: Check::Validator, .. }))));
    assert_eq!(h.core.count(), 0);
    let mut config = writable(1);
    config.signer = Some(Box::new(Broken));
    let mut h = Harness::new(config);
    let before = h.core.clock();
    assert!(matches!(h.write(b"k", b"v", None), Some(Err(WriteError::Signer { .. }))));
    assert_eq!(h.core.count(), 0, "a failed signer releases nothing");
    assert!(h.core.clock() > before, "its stamp is taken, never to be reused");
    assert!(h.batches.is_empty());
}

/// Every verdict: kept, not greater, and refused by each check; a policy or validator that panics
/// refuses; an entry of another collection is never kept (002 FR-002, FR-004, FR-008, FR-014).
#[test]
fn entries_from_elsewhere_are_judged_before_they_are_kept() {
    let author = throwaway(2);
    let mut h = Harness::new(open_to_all());
    let older = by(&author, b"k", NOW - 10, b"old");
    let newer = by(&author, b"k", NOW - 5, b"new");
    assert_eq!(h.apply(newer.encoded()), Some(Verdict::Kept { winner: newer.clone() }));
    assert_eq!(h.apply(older.encoded()), Some(Verdict::NotGreater { held: newer.clone() }));
    assert_eq!(h.apply(newer.encoded()), Some(Verdict::NotGreater { held: newer.clone() }), "an identical entry changes nothing");
    let refused = |verdict: Option<Verdict>| match verdict {
        Some(Verdict::Refused { check, .. }) => check,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert_eq!(refused(h.apply(&[0; MAX_ENCODED_TEST])), Check::Size);
    let mut trailing = newer.encoded().to_vec();
    trailing.push(0);
    assert_eq!(refused(h.apply(&trailing)), Check::Encoding);
    let foreign = signed(&author, [1; 32], b"k", Stamp { time: NOW, counter: 0 }, b"x");
    assert_eq!(refused(h.apply(foreign.encoded())), Check::Collection);
    assert_eq!(h.core.read(b"k"), Some(newer.clone()), "another collection's entry is never kept");
    let ahead = by(&author, b"k", NOW + HOUR, b"x");
    assert_eq!(refused(h.apply(ahead.encoded())), Check::Future);
    let ticket = h.next();
    h.core.apply(ticket, ahead.encoded(), Some(NOW + HOUR - 1));
    h.pump();
    assert!(matches!(h.replies.remove(&ticket), Some(Reply::Verdict(Verdict::Kept { .. }))), "taken once the clock caught up");
    let mut forged = by(&author, b"k", NOW, b"x").encoded().to_vec();
    let last = forged.len() - 1;
    forged[last] ^= 1;
    assert_eq!(refused(h.apply(&forged)), Check::Signature);
    let mut config = Config::new(ID);
    config.policy = Box::new(Policy::Function(Box::new(|_, _| panic!("a broken policy"))));
    let mut h = Harness::new(config);
    assert_eq!(refused(h.apply(newer.encoded())), Check::Policy);
    let mut config = open_to_all();
    struct Panics;
    impl Validator for Panics {
        /// Panics.
        fn validates(&self, _: &View<'_>) -> Result<(), Refusal> {
            panic!("a broken validator")
        }
    }
    config.validator = Some(Box::new(Panics));
    let mut h = Harness::new(config);
    assert_eq!(refused(h.apply(newer.encoded())), Check::Validator);
    let mut config = open_to_all();
    config.max_entries = 1;
    let mut h = Harness::new(config);
    h.apply(newer.encoded()).unwrap();
    assert_eq!(refused(h.apply(by(&author, b"j", NOW, b"x").encoded())), Check::Bound);
    assert!(h.events.iter().any(|event| matches!(event, Event::Refused { check: Check::Bound, .. })));
}

/// The largest bytes the tests offer as one entry: over the bound.
const MAX_ENCODED_TEST: usize = entry::MAX_ENCODED + 1;

/// *own key*: an entry whose key begins with its author's key is kept, one under another's refused
/// (002 FR-003).
#[test]
fn each_member_writes_only_its_own_record() {
    let member = throwaway(3);
    let other = throwaway(4);
    let mut config = Config::new(ID);
    config.policy = Box::new(Policy::OwnKey);
    let mut h = Harness::new(config);
    let own = [&member.public()[..], b"/record"].concat();
    let record = by(&member, &own, NOW, b"addresses");
    assert!(matches!(h.apply(record.encoded()), Some(Verdict::Kept { .. })));
    let forged = by(&other, &own, NOW + 1, b"mine now");
    assert!(matches!(h.apply(forged.encoded()), Some(Verdict::Refused { check: Check::Policy, .. })));
    let mut config = Config::new(ID);
    config.policy = Box::new(Policy::Authors(vec![Grant { author: member.public(), prefix: Some(b"net/".to_vec()) }]));
    let mut h = Harness::new(config);
    assert!(matches!(h.apply(by(&member, b"net/mtu", NOW, b"1").encoded()), Some(Verdict::Kept { .. })));
    assert!(matches!(h.apply(by(&member, b"dns", NOW, b"1").encoded()), Some(Verdict::Refused { check: Check::Policy, .. })));
}

/// While a batch is in flight, what arrives is judged against the state it will leave and gathered;
/// once it is confirmed, the gathered changes are stored together; reads see only what was confirmed
/// (research R6; `specs/003-storage` FR-002).
#[test]
fn changes_gather_while_a_batch_is_in_flight() {
    let author = throwaway(5);
    let mut h = Harness::new(open_to_all());
    h.hold = true;
    assert_eq!(h.apply(by(&author, b"a", NOW, b"1").encoded()), None, "no verdict before the storage confirms");
    assert_eq!(h.core.read(b"a"), None, "reads see only what was confirmed");
    for key in [b"b", b"c", b"d"] {
        assert_eq!(h.apply(by(&author, key, NOW, b"1").encoded()), None);
    }
    assert!(matches!(h.apply(by(&author, b"a", NOW - 1, b"0").encoded()), Some(Verdict::NotGreater { .. })), "judged against what the batch will leave");
    h.hold = false;
    h.confirm();
    assert_eq!(h.batches.len(), 2);
    assert_eq!(h.batches[0].keep.len(), 1);
    assert_eq!(h.batches[1].keep.len(), 3, "the gathered changes are stored together");
    assert_eq!(h.core.count(), 4);
    assert_eq!(h.replies.len(), 4);
}

/// A batch the storage fails leaves the collection as it was, answers its changes with the cause and
/// publishes nothing of them; what was gathered meanwhile is judged again against what is held
/// (`specs/003-storage` FR-002).
#[test]
fn a_failed_batch_changes_nothing() {
    let author = throwaway(6);
    let mut h = Harness::new(writable(7));
    h.hold = true;
    let ticket = h.ticket + 1;
    assert!(h.write(b"k", b"1", None).is_none());
    assert!(h.apply(by(&author, b"j", NOW, b"1").encoded()).is_none());
    h.fail();
    assert!(matches!(h.replies.remove(&ticket), Some(Reply::Written(Err(WriteError::Storage { .. })))));
    assert_eq!(h.core.read(b"k"), None);
    assert!(h.events.is_empty(), "nothing of a failed batch is published");
    assert!(h.held.is_some(), "the gathered entry is judged again and cut into the next batch");
    h.hold = false;
    h.confirm();
    assert_eq!(h.core.read(b"j").map(|entry| entry.value().to_vec()), Some(b"1".to_vec()));
    assert_eq!(h.core.count(), 1);
}

/// An equivocation: neither entry is kept, whichever came first; the proof is kept and stored; later
/// entries of that author for that key not stamped above it are refused, one above it kept; an older
/// entry of another author is taken again; the bound of 64 proofs (001 FR-011, SC-005).
#[test]
fn an_author_that_equivocates_is_caught() {
    let liar = throwaway(8);
    let honest = throwaway(9);
    for flip in [false, true] {
        let mut h = Harness::new(open_to_all());
        let older = by(&honest, b"k", NOW - 100, b"old");
        h.apply(older.encoded()).unwrap();
        let one = by(&liar, b"k", NOW, b"600");
        let two = by(&liar, b"k", NOW, b"620");
        let (first, second) = if flip { (&two, &one) } else { (&one, &two) };
        assert!(matches!(h.apply(first.encoded()), Some(Verdict::Kept { .. })));
        assert!(matches!(h.apply(second.encoded()), Some(Verdict::Refused { check: Check::Equivocation, .. })));
        assert_eq!(h.core.read(b"k"), None, "neither entry wins");
        assert!(h.events.iter().any(|event| matches!(event, Event::Equivocation(_))));
        assert_eq!(h.batches.last().unwrap().proofs_add.len(), 1, "the proof is stored");
        assert!(matches!(h.apply(by(&liar, b"k", NOW - 1, b"x").encoded()), Some(Verdict::Refused { check: Check::Equivocation, .. })));
        assert!(matches!(h.apply(older.encoded()), Some(Verdict::Kept { .. })), "an older entry is taken again");
        let above = signed(&liar, ID, b"k", Stamp { time: NOW, counter: 1 }, b"honest now");
        assert!(matches!(h.apply(above.encoded()), Some(Verdict::Kept { .. })));
    }
    let mut h = Harness::new(open_to_all());
    for n in 0..70u64 {
        let key = format!("k{n}").into_bytes();
        h.apply(by(&liar, &key, NOW, b"a").encoded()).unwrap();
        h.apply(by(&liar, &key, NOW, b"b").encoded()).unwrap();
    }
    assert_eq!(h.core.held.proofs.len(), MAX_PROOFS, "the oldest leave first");
    assert!(h.core.held.proofs.front().unwrap().1.key() == b"k6");
}

/// A write after a hard removal still wins over the removed entry offered again, on a copy with no
/// clock whose removed entry was stamped an hour ahead, and across a restart (001 FR-007).
#[test]
fn a_write_after_a_hard_removal_still_wins() {
    let elsewhere = throwaway(10);
    let mut h = Harness::new(writable(11));
    let ahead = by(&elsewhere, b"k", NOW + HOUR, b"from the future");
    let ticket = h.next();
    h.core.apply(ticket, ahead.encoded(), None);
    h.pump();
    h.remove(b"k").unwrap().unwrap();
    let storage = h.storage.clone();
    let mut h = Harness::over(writable(11), storage);
    let write = h.write(b"k", b"now", None).unwrap().unwrap();
    assert!(write > ahead);
    let ticket = h.next();
    h.core.apply(ticket, ahead.encoded(), None);
    h.pump();
    assert!(matches!(h.replies.remove(&ticket), Some(Reply::Verdict(Verdict::NotGreater { .. }))));
    assert_eq!(h.core.read(b"k"), Some(write));
}

/// The policy changes: a new judgement takes out the entries it now refuses, publishing each with its
/// reason, in one batch; offered again, they are refused (002 FR-010).
#[test]
fn the_policy_changes_and_the_collection_follows() {
    let kept = throwaway(12);
    let dropped = throwaway(13);
    let banned = Arc::new(AtomicBool::new(false));
    let dropped_key = dropped.public();
    let flag = banned.clone();
    let mut config = Config::new(ID);
    config.policy = Box::new(Policy::Function(Box::new(move |author, _| {
        if flag.load(Ordering::SeqCst) && author == &dropped_key { Err(Refusal::new("banned")) } else { Ok(()) }
    })));
    let mut h = Harness::new(config);
    h.apply(by(&kept, b"a", NOW, b"1").encoded()).unwrap();
    h.apply(by(&dropped, b"b", NOW, b"1").encoded()).unwrap();
    h.apply(by(&dropped, b"c", NOW, b"1").encoded()).unwrap();
    assert_eq!(h.judge_again().unwrap(), vec![]);
    banned.store(true, Ordering::SeqCst);
    let batches = h.batches.len();
    let removed = h.judge_again().unwrap();
    assert_eq!(removed.len(), 2);
    assert_eq!(h.batches.len(), batches + 1, "one batch");
    assert_eq!(h.batches.last().unwrap().drop.len(), 2);
    assert_eq!(h.core.count(), 1);
    assert!(h.events.iter().any(|event| matches!(event, Event::Removed { why: Removal::Refused { check: Check::Policy, .. }, .. })));
    assert!(matches!(h.apply(by(&dropped, b"b", NOW + 1, b"2").encoded()), Some(Verdict::Refused { check: Check::Policy, .. })));
}

/// Judging gives the verdict applying would, and leaves the collection identical: entries, clock,
/// events and storage (002 FR-009, SC-005).
#[test]
fn a_relay_asks_before_it_passes_an_entry_on() {
    let author = throwaway(14);
    let liar = throwaway(15);
    let mut config = open_to_all();
    config.max_entries = 3;
    let mut h = Harness::new(config);
    h.apply(by(&author, b"held", NOW, b"1").encoded()).unwrap();
    h.apply(by(&liar, b"lie", NOW, b"a").encoded()).unwrap();
    let offers: Vec<Vec<u8>> = vec![
        by(&author, b"held", NOW + 1, b"2").encoded().to_vec(),
        by(&author, b"held", NOW - 1, b"0").encoded().to_vec(),
        by(&author, b"new", NOW, b"1").encoded().to_vec(),
        by(&liar, b"lie", NOW, b"b").encoded().to_vec(),
        signed(&author, [1; 32], b"k", Stamp::default(), b"x").encoded().to_vec(),
        vec![0x88],
    ];
    for offer in offers {
        let clock = h.core.clock();
        let count = h.core.count();
        let (events, batches) = (h.events.len(), h.batches.len());
        let judged = h.core.judge(&offer, Some(NOW));
        assert!(h.core.outputs().is_empty(), "judging asks nothing of the driver");
        assert_eq!((h.core.clock(), h.core.count(), h.events.len(), h.batches.len()), (clock, count, events, batches));
        let mut copy = Harness::over(open_to_all(), h.storage.clone());
        copy.core.bounds = h.core.bounds;
        let applied = copy.apply(&offer).unwrap();
        let same = match (&judged, &applied) {
            (Verdict::Refused { check: a, .. }, Verdict::Refused { check: b, .. }) => a == b,
            (a, b) => a == b,
        };
        assert!(same, "judged {judged:?}, applied {applied:?}");
    }
}

/// Opening checks every stored entry: one byte flipped inside one, or an entry stored under another
/// key, stops the opening, naming the key; the policy refuses what it no longer allows, taken out at
/// once (`specs/003-storage` FR-004).
#[test]
fn a_damaged_storage_is_caught_when_the_collection_opens() {
    let author = throwaway(16);
    let mut h = Harness::new(open_to_all());
    h.apply(by(&author, b"k", NOW, b"1").encoded()).unwrap();
    h.apply(by(&author, b"j", NOW, b"1").encoded()).unwrap();
    let mut loaded = h.storage.clone().load(&ID).unwrap();
    let (key, bytes) = &mut loaded.entries[1];
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0x10;
    let key = key.clone();
    match Core::open(open_to_all(), loaded).map(|(core, _)| core) {
        Err(OpenError::Damaged { key: named, .. }) => assert_eq!(named, key),
        other => panic!("expected the damage caught, got {other:?}"),
    }
    let mut loaded = h.storage.clone().load(&ID).unwrap();
    loaded.entries[0].0 = b"elsewhere".to_vec();
    assert!(matches!(Core::open(open_to_all(), loaded).map(|(core, _)| core), Err(OpenError::Damaged { .. })));
    let h = Harness::over(Config::new(ID), h.storage.clone());
    assert_eq!(h.core.count(), 0, "the policy *none* takes out what it no longer allows");
    assert_eq!(h.storage.clone().load(&ID).unwrap().entries.len(), 0);
}
