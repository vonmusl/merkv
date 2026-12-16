//! The collection (`specs/002-collections`): entries under one identifier, every one judged before it
//! is kept — on its own, then by the policy, the validator, the order and the bounds —, kept only once
//! the storage confirmed it, and published.
//!
//! [`Core`] is the collection as a state machine with no input or output (constitution, rule 6;
//! research R6). It takes the application's calls, entries from elsewhere, the time and the storage's
//! answers, and gives back [`Output`]s: batches to store, bytes to sign, replies and events. One batch
//! is in flight at a time; what arrives meanwhile is judged against the state the batch will leave,
//! gathered, and stored together in the next — group commit, so a durable commit on an SD card is paid
//! once for many changes. A batch that fails fails its changes, and what was gathered is judged again
//! against what is held. `runtime` drives the core on tokio; without it, the application does.

mod bounds;
mod events;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use bounds::{Bounds, Usage, fits};
pub use events::{Event, Removal};

pub use crate::entry::Check;
use crate::entry::{self, Cause, Entry, MAX_FUTURE_BOUND, MAX_KEY, MAX_VALUE, Operation, Proof, Stamp, View};
use crate::policy::{Policy, Validator, WriterPolicy, ask_policy, ask_validator};
use crate::signer::{Signer, SignerError};
use crate::storage::{Batch, Loaded, StorageError};
use crate::{crypto, key_text, short};

/// The most proofs of equivocation a collection keeps, the oldest leaving first
/// (`specs/001-entries`, *Limits*).
pub const MAX_PROOFS: usize = 64;

/// The most keys a collection remembers having told the application were refused by a bound, so
/// that it tells once per key without the memory of it growing past a bound of its own.
const MAX_TOLD: usize = 1_024;

/// The name the driver gives a call, which the core's reply carries back.
pub type Ticket = u64;

/// A collection's configuration (FR-001): typed structures, validated whole before anything opens.
pub struct Config {
    /// The collection's 32-byte identifier.
    pub id: [u8; 32],
    /// Who may write which keys; *none* when the application gives no other.
    pub policy: Box<dyn WriterPolicy>,
    /// Which entries are accepted; with none, every value is.
    pub validator: Option<Box<dyn Validator>>,
    /// What signs the copy's writes; with none, the collection is read-only.
    pub signer: Option<Box<dyn Signer>>,
    /// The most entries held: 1 to 1 048 576, 4 096 by default.
    pub max_entries: u32,
    /// The most bytes of entries held: up to 4 GiB, 16 MiB by default.
    pub max_bytes: u64,
    /// The keys in one page of a read by prefix: 1 to 4 096, 256 by default.
    pub page: u16,
    /// How far ahead of the copy's clock an entry may be stamped: up to an hour, 300 s by default.
    pub future_bound: Duration,
}

impl Config {
    /// The configuration of the collection `id`, every other option at its default: no writer, no
    /// validator, no signer.
    pub fn new(id: [u8; 32]) -> Config {
        Config {
            id,
            policy: Box::new(Policy::None),
            validator: None,
            signer: None,
            max_entries: 4_096,
            max_bytes: 16 * 1024 * 1024,
            page: 256,
            future_bound: Duration::from_secs(300),
        }
    }

    /// Checks every option against its bound (FR-001), naming the first one out of range with its
    /// value and the bound.
    pub fn validate(&self) -> Result<(), OpenError> {
        let refuse = |option, value: String, bound| Err(OpenError::Config { collection: self.id, option, value, bound });
        if !(1..=1_048_576).contains(&self.max_entries) {
            return refuse("max_entries", self.max_entries.to_string(), "1 to 1 048 576");
        }
        if !(1..=4 * 1024 * 1024 * 1024).contains(&self.max_bytes) {
            return refuse("max_bytes", self.max_bytes.to_string(), "1 to 4 GiB");
        }
        if !(1..=4_096).contains(&self.page) {
            return refuse("page", self.page.to_string(), "1 to 4 096");
        }
        if self.future_bound > Duration::from_micros(MAX_FUTURE_BOUND) {
            return refuse("future_bound", format!("{:?}", self.future_bound), "0 to 3 600 s");
        }
        Ok(())
    }
}

/// What a collection judged an entry to be (FR-008, FR-009).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Kept: the entry is the key's new winner.
    Kept { winner: Entry },
    /// Not greater than the entry the key holds, which stays.
    NotGreater { held: Entry },
    /// Refused by a check, with its reason.
    Refused { check: Check, reason: String },
    /// Judged to be kept, but the storage failed the batch that held it: nothing changed.
    Failed { reason: String },
}

/// What a hard removal took out (FR-007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removed {
    /// The entry the key held.
    Taken(Entry),
    /// Nothing: the key held no entry.
    Nothing,
}

/// One page of a read by prefix (FR-011).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The entries, in the order of their keys' bytes.
    pub entries: Vec<Entry>,
    /// Where the next page starts, or none when this is the last.
    pub next: Option<Vec<u8>>,
}

/// A failure to open a collection (FR-001, FR-015; `specs/003-storage` FR-004).
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// An option of the configuration out of its bound.
    #[error("opening collection {} failed: the option {option} is {value}, outside its bound of {bound}", short(.collection))]
    Config { collection: [u8; 32], option: &'static str, value: String, bound: &'static str },
    /// The collection is open already on this copy.
    #[error("opening collection {} failed: it is open already on this copy", short(.collection))]
    AlreadyOpen { collection: [u8; 32] },
    /// The storage failed to load it.
    #[error("opening collection {} failed: {source}", short(.collection))]
    Storage { collection: [u8; 32], source: StorageError },
    /// A stored entry or proof does not check: the storage was damaged.
    #[error("opening collection {} failed: what is stored at key {} is damaged: {source}", short(.collection), key_text(.key))]
    Damaged { collection: [u8; 32], key: Vec<u8>, source: Box<dyn std::error::Error + Send + Sync> },
    /// The thread that owns the storage did not start.
    #[error("opening the store failed: its storage's thread did not start: {source}")]
    Thread { source: std::io::Error },
    /// The store that would open it has stopped.
    #[error("opening collection {} failed: the store has stopped", short(.collection))]
    Stopped { collection: [u8; 32] },
}

/// A failure to write (FR-006, FR-015).
#[derive(Debug, Clone, thiserror::Error)]
pub enum WriteError {
    /// The collection has no signer.
    #[error("writing to collection {} failed: it has no signer, so it is read-only", short(.collection))]
    ReadOnly { collection: [u8; 32] },
    /// The key or the value is outside its bound: the entry's error names the collection and the key.
    #[error("writing failed: {source}")]
    Entry { source: entry::Error },
    /// A check refused the write before anything was signed.
    #[error("writing key {} to collection {} failed: the {check} refused it: {reason}", key_text(.key), short(.collection))]
    Refused { collection: [u8; 32], key: Vec<u8>, check: Check, reason: String },
    /// The signer failed.
    #[error("writing key {} to collection {} failed: {source}", key_text(.key), short(.collection))]
    Signer { collection: [u8; 32], key: Vec<u8>, source: SignerError },
    /// The signer gave a signature that does not verify.
    #[error("writing key {} to collection {} failed: the signer's signature does not verify under its key", key_text(.key), short(.collection))]
    Signature { collection: [u8; 32], key: Vec<u8> },
    /// While the write was being signed, a newer entry of the key arrived and was kept.
    #[error("writing key {} to collection {} failed: a newer entry of the key, by {}, was kept while it was signed", key_text(.key), short(.collection), short(.held.author()))]
    Superseded { collection: [u8; 32], key: Vec<u8>, held: Entry },
    /// The storage failed the batch that held the write.
    #[error("writing key {} to collection {} failed: {source}", key_text(.key), short(.collection))]
    Storage { collection: [u8; 32], key: Vec<u8>, source: Arc<StorageError> },
    /// The collection has stopped.
    #[error("writing to collection {} failed: the collection has stopped", short(.collection))]
    Stopped { collection: [u8; 32] },
}

/// A failure of a hard removal (FR-007, FR-015).
#[derive(Debug, Clone, thiserror::Error)]
pub enum RemoveError {
    /// The storage failed the batch that held the removal.
    #[error("removing key {} from collection {} failed: {source}", key_text(.key), short(.collection))]
    Storage { collection: [u8; 32], key: Vec<u8>, source: Arc<StorageError> },
    /// The collection has stopped.
    #[error("removing a key from collection {} failed: the collection has stopped", short(.collection))]
    Stopped { collection: [u8; 32] },
}

/// A failure of a new judgement (FR-010, FR-015).
#[derive(Debug, Clone, thiserror::Error)]
pub enum JudgeError {
    /// The storage failed the batch that held the removals.
    #[error("judging collection {} again failed: {source}", short(.collection))]
    Storage { collection: [u8; 32], source: Arc<StorageError> },
    /// The collection has stopped.
    #[error("judging collection {} again failed: the collection has stopped", short(.collection))]
    Stopped { collection: [u8; 32] },
}

/// A failure to read (FR-011, FR-015).
#[derive(Debug, Clone, thiserror::Error)]
pub enum ReadError {
    /// A prefix longer than any key.
    #[error("reading collection {} failed: a prefix of {size} bytes, over the bound of {max} on keys", short(.collection))]
    Prefix { collection: [u8; 32], size: usize, max: usize },
    /// The collection has stopped.
    #[error("reading collection {} failed: the collection has stopped", short(.collection))]
    Stopped { collection: [u8; 32] },
}

/// A failure to subscribe (FR-013, FR-015).
#[derive(Debug, Clone, thiserror::Error)]
pub enum SubscribeError {
    /// The collection has stopped.
    #[error("subscribing to collection {} failed: the collection has stopped", short(.collection))]
    Stopped { collection: [u8; 32] },
}

/// The answer to a call that changes the collection, given once the change is confirmed or refused.
#[derive(Debug, Clone)]
pub enum Reply {
    /// The answer to a write: the entry kept, or why not.
    Written(Result<Entry, WriteError>),
    /// The answer to a hard removal.
    Removed(Result<Removed, RemoveError>),
    /// The answer to an entry from elsewhere.
    Verdict(Verdict),
    /// The answer to a new judgement: what it took out.
    Judged(Result<Vec<Removed>, JudgeError>),
}

/// What the core asks of its driver.
#[derive(Debug, Clone)]
pub enum Output {
    /// Store this batch, and tell the core the result with [`Core::stored`].
    Store(Batch),
    /// Have the signer sign these bytes for this write, and give the result to [`Core::signed`].
    Sign { ticket: Ticket, message: Vec<u8> },
    /// Answer this call.
    Reply { ticket: Ticket, reply: Reply },
    /// Publish this event to every subscriber.
    Publish(Event),
}

/// The entries and proofs of a collection, as held or as they will be.
#[derive(Debug, Clone, Default)]
struct State {
    entries: BTreeMap<Vec<u8>, Entry>,
    proofs: VecDeque<(u64, Proof)>,
    usage: Usage,
}

impl State {
    /// Sets what `key` holds, counting the entries and bytes: the one way the entries change.
    fn set(&mut self, key: &[u8], entry: Option<Entry>) {
        let old = match entry {
            Some(entry) => {
                self.usage = self.usage.with(&entry);
                self.entries.insert(key.to_vec(), entry)
            }
            None => self.entries.remove(key),
        };
        if let Some(old) = old {
            self.usage = self.usage.without(&old);
        }
    }
}

/// A change judged and gathered, with what it needs to be confirmed, failed or judged again.
#[derive(Debug, Clone)]
enum Change {
    /// A write of this copy.
    Write { ticket: Ticket, entry: Entry, replaced: Option<Entry> },
    /// An entry from elsewhere.
    Apply { ticket: Option<Ticket>, entry: Entry, replaced: Option<Entry> },
    /// An entry that proved its author equivocated: the entry held for the key taken out, the proof
    /// kept.
    Equivocation { ticket: Option<Ticket>, entry: Entry, removed: Entry, proof: Proof, reason: String },
    /// A hard removal the application asked for.
    Remove { ticket: Ticket, key: Vec<u8>, entry: Entry },
    /// Entries a new judgement refused.
    Refusals { ticket: Option<Ticket>, removed: Vec<(Entry, Check, String)> },
}

/// The batch in flight: the changes it carries and what each key and the proofs will be once it is
/// confirmed.
#[derive(Debug)]
struct Flight {
    changes: Vec<Change>,
    keys: Vec<(Vec<u8>, Option<Entry>)>,
    proofs: VecDeque<(u64, Proof)>,
}

/// A write stamped and waiting for its signature.
#[derive(Debug)]
struct Unsigned {
    key: Vec<u8>,
    value: Vec<u8>,
    stamp: Stamp,
}

/// Where an entry being judged came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// A write of this copy.
    Write,
    /// Another copy, or the storage.
    Elsewhere,
}

/// What judging an entry against the state ahead found.
#[derive(Debug)]
enum Judgement {
    /// Refused by a check.
    Refuse(Check, String),
    /// Not greater than the entry held.
    NotGreater(Entry),
    /// Kept, replacing what the key held.
    Keep(Option<Entry>),
    /// The proof that its author equivocated, with the entry held that it equivocated with.
    Equivocate(Entry, Proof),
}

/// One collection as a state machine with no input or output.
pub struct Core {
    id: [u8; 32],
    policy: Box<dyn WriterPolicy>,
    validator: Option<Box<dyn Validator>>,
    author: Option<[u8; 32]>,
    bounds: Bounds,
    page: usize,
    future_bound: u64,
    /// What the storage confirmed: what reads see.
    held: State,
    /// What the batch in flight and the changes gathered will leave: what judgements see.
    ahead: State,
    /// The copy's clock: the greatest stamp written or kept; it never moves back.
    clock: Stamp,
    next_proof: u64,
    flight: Option<Flight>,
    draft: Vec<Change>,
    touched: BTreeSet<Vec<u8>>,
    signing: BTreeMap<Ticket, Unsigned>,
    told: BTreeSet<Vec<u8>>,
    outputs: VecDeque<Output>,
}

/// Checks every stored entry on its own and against the key it is stored under, and every proof
/// (`specs/003-storage` FR-004): a damaged storage stops the opening, naming the key and the cause.
fn load_state(id: &[u8; 32], loaded: Loaded) -> Result<(State, Stamp, u64), OpenError> {
    let damaged = |key: &[u8], source: Box<dyn std::error::Error + Send + Sync>| OpenError::Damaged { collection: *id, key: key.to_vec(), source };
    let mut state = State::default();
    let mut clock = loaded.clock;
    for (key, bytes) in loaded.entries {
        let entry = entry::check(&bytes, id, None, 0).map_err(|refused| damaged(&key, Box::new(refused.error)))?;
        if entry.key() != key.as_slice() {
            let cause = format!("the entry stored there is of key {}", key_text(entry.key()));
            return Err(damaged(&key, cause.into()));
        }
        clock = clock.max(entry.stamp());
        state.set(&key, Some(entry));
    }
    let mut next_proof = 0;
    for (number, [first, second]) in loaded.proofs {
        let label = format!("proof {number}").into_bytes();
        let first = entry::check(&first, id, None, 0).map_err(|refused| damaged(&label, Box::new(refused.error)))?;
        let second = entry::check(&second, id, None, 0).map_err(|refused| damaged(&label, Box::new(refused.error)))?;
        let proof = Proof::new(first, second).ok_or_else(|| damaged(&label, "its two entries are not an equivocation".into()))?;
        state.proofs.push_back((number, proof));
        next_proof = next_proof.max(number + 1);
    }
    while state.proofs.len() > MAX_PROOFS {
        state.proofs.pop_front();
    }
    Ok((state, clock, next_proof))
}

impl Core {
    /// Queues an output for the driver.
    fn emit(&mut self, output: Output) {
        self.outputs.push_back(output);
    }

    /// Queues a reply to the call `ticket`.
    fn reply(&mut self, ticket: Ticket, reply: Reply) {
        self.emit(Output::Reply { ticket, reply });
    }

    /// Sets what `key` will hold, noting the key for the next batch: the one way the state ahead
    /// changes.
    fn set_ahead(&mut self, key: &[u8], entry: Option<Entry>) {
        self.ahead.set(key, entry);
        self.touched.insert(key.to_vec());
    }

    /// Moves the copy's clock to `stamp` when it is above it; it never moves back (`specs/001-entries`
    /// FR-007).
    fn observe(&mut self, stamp: Stamp) {
        self.clock = self.clock.max(stamp);
    }

    /// Keeps `proof` ahead under a new number, the oldest leaving past the bound.
    fn keep_proof(&mut self, proof: Proof) {
        let number = self.next_proof;
        self.next_proof += 1;
        self.ahead.proofs.push_back((number, proof));
        while self.ahead.proofs.len() > MAX_PROOFS {
            self.ahead.proofs.pop_front();
        }
    }

    /// Judges an entry that passed its checks on its own against the state ahead: the proofs held,
    /// the policy, the validator, the order, the bounds (FR-008).
    fn judge_kept(&self, entry: &Entry) -> Judgement {
        if let Some((_, proof)) = self.ahead.proofs.iter().find(|(_, proof)| proof.refuses(entry)) {
            let reason = entry.error(Operation::Compare, Cause::Equivocated { stamp: proof.stamp() }).to_string();
            return Judgement::Refuse(Check::Equivocation, reason);
        }
        if let Err(refusal) = ask_policy(self.policy.as_ref(), entry.author(), entry.key()) {
            return Judgement::Refuse(Check::Policy, refusal.reason);
        }
        if let Err(refusal) = ask_validator(self.validator.as_deref(), &entry.view()) {
            return Judgement::Refuse(Check::Validator, refusal.reason);
        }
        let held = self.ahead.entries.get(entry.key());
        if let Some(held) = held
            && held.author() == entry.author()
            && held.stamp() == entry.stamp()
            && held != entry
            && let Some(proof) = Proof::new(held.clone(), entry.clone())
        {
            return Judgement::Equivocate(held.clone(), proof);
        }
        if !entry::merge(held, entry) {
            return Judgement::NotGreater(held.cloned().unwrap_or_else(|| entry.clone()));
        }
        if let Err(full) = fits(self.bounds, self.ahead.usage, held, entry.encoded().len() as u64) {
            return Judgement::Refuse(Check::Bound, full.reason(entry.key()));
        }
        Judgement::Keep(held.cloned())
    }

    /// Tells the subscribers an entry from elsewhere was refused — a bound once per key.
    fn publish_refusal(&mut self, digest: [u8; 32], key: Option<&[u8]>, check: Check, reason: &str) {
        if check == Check::Bound
            && let Some(key) = key
        {
            if self.told.contains(key) || self.told.len() >= MAX_TOLD {
                return;
            }
            self.told.insert(key.to_vec());
        }
        self.emit(Output::Publish(Event::Refused { entry_digest: digest, check, reason: reason.to_string() }));
    }

    /// Answers a refused change: a write with its error, an entry from elsewhere with its verdict and
    /// an event.
    fn refuse(&mut self, ticket: Option<Ticket>, entry: &Entry, origin: Origin, check: Check, reason: String) {
        match origin {
            Origin::Write => {
                let error = WriteError::Refused { collection: self.id, key: entry.key().to_vec(), check, reason };
                if let Some(ticket) = ticket {
                    self.reply(ticket, Reply::Written(Err(error)));
                }
            }
            Origin::Elsewhere => {
                self.publish_refusal(entry.digest(), Some(entry.key()), check, &reason);
                if let Some(ticket) = ticket {
                    self.reply(ticket, Reply::Verdict(Verdict::Refused { check, reason }));
                }
            }
        }
    }

    /// Cuts the next batch from what was gathered, when no batch is in flight: what each touched key
    /// will hold, the proofs added and dropped, and the copy's clock.
    fn cut(&mut self) {
        if self.flight.is_some() || self.draft.is_empty() {
            return;
        }
        let mut batch = Batch {
            collection: self.id,
            keep: Vec::new(),
            drop: Vec::new(),
            proofs_add: Vec::new(),
            proofs_drop: Vec::new(),
            clock: self.clock,
        };
        let mut keys = Vec::new();
        for key in mem::take(&mut self.touched) {
            let entry = self.ahead.entries.get(&key).cloned();
            match &entry {
                Some(entry) => batch.keep.push((key.clone(), entry.encoded().to_vec())),
                None if self.held.entries.contains_key(&key) => batch.drop.push(key.clone()),
                None => {}
            }
            keys.push((key, entry));
        }
        let held: BTreeSet<u64> = self.held.proofs.iter().map(|(number, _)| *number).collect();
        let ahead: BTreeSet<u64> = self.ahead.proofs.iter().map(|(number, _)| *number).collect();
        for (number, proof) in &self.ahead.proofs {
            if !held.contains(number) {
                let (first, second) = proof.entries();
                batch.proofs_add.push((*number, [first.encoded().to_vec(), second.encoded().to_vec()]));
            }
        }
        batch.proofs_drop = held.difference(&ahead).copied().collect();
        let changes = mem::take(&mut self.draft);
        self.flight = Some(Flight { changes, keys, proofs: self.ahead.proofs.clone() });
        self.emit(Output::Store(batch));
    }

    /// Judges an entry that passed its checks on its own, and gathers what it changes for the next
    /// batch: the one path every entry takes to be kept.
    fn stage_entry(&mut self, ticket: Option<Ticket>, entry: Entry, origin: Origin) {
        match self.judge_kept(&entry) {
            Judgement::Refuse(check, reason) => self.refuse(ticket, &entry, origin, check, reason),
            Judgement::NotGreater(held) => match (origin, ticket) {
                (Origin::Elsewhere, Some(ticket)) => self.reply(ticket, Reply::Verdict(Verdict::NotGreater { held })),
                (Origin::Elsewhere, None) => {}
                (Origin::Write, Some(ticket)) => {
                    let error = WriteError::Superseded { collection: self.id, key: entry.key().to_vec(), held };
                    self.reply(ticket, Reply::Written(Err(error)));
                }
                (Origin::Write, None) => {}
            },
            Judgement::Keep(replaced) => {
                self.observe(entry.stamp());
                self.set_ahead(entry.key(), Some(entry.clone()));
                let change = match (origin, ticket) {
                    (Origin::Write, Some(ticket)) => Change::Write { ticket, entry, replaced },
                    _ => Change::Apply { ticket, entry, replaced },
                };
                self.draft.push(change);
            }
            Judgement::Equivocate(removed, proof) => {
                let reason = entry.error(Operation::Compare, Cause::Equivocated { stamp: proof.stamp() }).to_string();
                self.set_ahead(entry.key(), None);
                self.keep_proof(proof.clone());
                self.draft.push(Change::Equivocation { ticket, entry, removed, proof, reason });
            }
        }
        self.cut();
    }

    /// Takes the entry of `key` out by a hard removal, or answers that it holds none.
    fn remove_key(&mut self, ticket: Ticket, key: &[u8]) {
        let Some(entry) = self.ahead.entries.get(key).cloned() else {
            self.reply(ticket, Reply::Removed(Ok(Removed::Nothing)));
            return;
        };
        self.set_ahead(key, None);
        self.draft.push(Change::Remove { ticket, key: key.to_vec(), entry });
        self.cut();
    }

    /// Judges every entry ahead again by the policy and the validator, taking out by a hard removal
    /// those they now refuse (FR-010; `specs/003-storage` FR-004).
    fn rejudge(&mut self, ticket: Option<Ticket>) {
        let mut removed = Vec::new();
        for entry in self.ahead.entries.values() {
            if let Err(refusal) = ask_policy(self.policy.as_ref(), entry.author(), entry.key()) {
                removed.push((entry.clone(), Check::Policy, refusal.reason));
            } else if let Err(refusal) = ask_validator(self.validator.as_deref(), &entry.view()) {
                removed.push((entry.clone(), Check::Validator, refusal.reason));
            }
        }
        if removed.is_empty() {
            if let Some(ticket) = ticket {
                self.reply(ticket, Reply::Judged(Ok(Vec::new())));
            }
            return;
        }
        for (entry, _, _) in &removed {
            self.set_ahead(entry.key(), None);
        }
        self.draft.push(Change::Refusals { ticket, removed });
        self.cut();
    }

    /// Stamps a write and gives the bytes to sign, after checking the bounds, the policy for the
    /// signer's key and the validator (FR-006): nothing is signed when a check refuses. The copy's
    /// clock moves to the stamp now, so no later write reuses it, even if this one fails.
    fn begin_write(&mut self, ticket: Ticket, key: &[u8], value: &[u8], now: Option<u64>) -> Result<Vec<u8>, WriteError> {
        let id = self.id;
        let author = self.author.ok_or(WriteError::ReadOnly { collection: id })?;
        let refused = |check, reason| WriteError::Refused { collection: id, key: key.to_vec(), check, reason };
        for (field, size, max) in [("key", key.len(), MAX_KEY), ("value", value.len(), MAX_VALUE)] {
            let min = if field == "key" { 1 } else { 0 };
            if size < min || size > max {
                let cause = Cause::Field { field, size: size as u64, min: min as u64, max: max as u64 };
                let source = entry::Error { operation: Operation::Encode, collection: Some(id), key: Some(key.to_vec()), author: Some(author), cause: Box::new(cause) };
                return Err(WriteError::Entry { source });
            }
        }
        ask_policy(self.policy.as_ref(), &author, key).map_err(|refusal| refused(Check::Policy, refusal.reason))?;
        let stamp = Stamp::next(self.clock, now);
        ask_validator(self.validator.as_deref(), &View::new(&id, key, value, &author, stamp))
            .map_err(|refusal| refused(Check::Validator, refusal.reason))?;
        let size = entry::encoded_len(key, stamp, value);
        fits(self.bounds, self.ahead.usage, self.ahead.entries.get(key), size).map_err(|full| refused(Check::Bound, full.reason(key)))?;
        self.observe(stamp);
        self.signing.insert(ticket, Unsigned { key: key.to_vec(), value: value.to_vec(), stamp });
        Ok(entry::signed_bytes(&id, key, &author, stamp, value))
    }

    /// Finishes a write with its signature: the entry made, and its signature checked, for nothing
    /// unchecked is kept.
    fn finish_write(&self, unsigned: Unsigned, signature: Result<[u8; 64], SignerError>) -> Result<Entry, WriteError> {
        let id = self.id;
        let key = unsigned.key.clone();
        let author = self.author.ok_or(WriteError::ReadOnly { collection: id })?;
        let signature = signature.map_err(|source| WriteError::Signer { collection: id, key: key.clone(), source })?;
        let entry = Entry::assemble(id, &unsigned.key, author, unsigned.stamp, &unsigned.value, signature)
            .map_err(|source| WriteError::Entry { source })?;
        entry.verify().map_err(|_| WriteError::Signature { collection: id, key })?;
        Ok(entry)
    }

    /// Answers a change and publishes what it did, once its batch is confirmed.
    fn confirm(&mut self, change: Change) {
        match change {
            Change::Write { ticket, entry, replaced } => {
                self.reply(ticket, Reply::Written(Ok(entry.clone())));
                self.emit(Output::Publish(Event::Kept { entry, replaced }));
            }
            Change::Apply { ticket, entry, replaced } => {
                if let Some(ticket) = ticket {
                    self.reply(ticket, Reply::Verdict(Verdict::Kept { winner: entry.clone() }));
                }
                self.emit(Output::Publish(Event::Kept { entry, replaced }));
            }
            Change::Equivocation { ticket, entry, removed, proof, reason } => {
                let why = Removal::Refused { check: Check::Equivocation, reason: reason.clone() };
                self.emit(Output::Publish(Event::Removed { key: removed.key().to_vec(), entry: removed, why }));
                self.emit(Output::Publish(Event::Equivocation(proof)));
                self.emit(Output::Publish(Event::Refused { entry_digest: entry.digest(), check: Check::Equivocation, reason: reason.clone() }));
                if let Some(ticket) = ticket {
                    self.reply(ticket, Reply::Verdict(Verdict::Refused { check: Check::Equivocation, reason }));
                }
            }
            Change::Remove { ticket, key, entry } => {
                self.told.clear();
                self.reply(ticket, Reply::Removed(Ok(Removed::Taken(entry.clone()))));
                self.emit(Output::Publish(Event::Removed { key, entry, why: Removal::Asked }));
            }
            Change::Refusals { ticket, removed } => {
                self.told.clear();
                let mut taken = Vec::with_capacity(removed.len());
                for (entry, check, reason) in removed {
                    taken.push(Removed::Taken(entry.clone()));
                    self.emit(Output::Publish(Event::Removed { key: entry.key().to_vec(), entry, why: Removal::Refused { check, reason } }));
                }
                if let Some(ticket) = ticket {
                    self.reply(ticket, Reply::Judged(Ok(taken)));
                }
            }
        }
    }

    /// Answers a change whose batch the storage failed, with the storage's cause; nothing of it is
    /// published (`specs/003-storage` FR-002).
    fn fail(&mut self, change: Change, error: &Arc<StorageError>) {
        let collection = self.id;
        match change {
            Change::Write { ticket, entry, .. } => {
                let error = WriteError::Storage { collection, key: entry.key().to_vec(), source: error.clone() };
                self.reply(ticket, Reply::Written(Err(error)));
            }
            Change::Apply { ticket: Some(ticket), .. } | Change::Equivocation { ticket: Some(ticket), .. } => {
                self.reply(ticket, Reply::Verdict(Verdict::Failed { reason: error.to_string() }));
            }
            Change::Remove { ticket, key, .. } => {
                self.reply(ticket, Reply::Removed(Err(RemoveError::Storage { collection, key, source: error.clone() })));
            }
            Change::Refusals { ticket: Some(ticket), .. } => {
                self.reply(ticket, Reply::Judged(Err(JudgeError::Storage { collection, source: error.clone() })));
            }
            Change::Apply { ticket: None, .. } | Change::Equivocation { ticket: None, .. } | Change::Refusals { ticket: None, .. } => {}
        }
    }

    /// Judges a gathered change again against what is held, after the batch before it failed.
    fn replay(&mut self, change: Change) {
        match change {
            Change::Write { ticket, entry, .. } => self.stage_entry(Some(ticket), entry, Origin::Write),
            Change::Apply { ticket, entry, .. } | Change::Equivocation { ticket, entry, .. } => {
                self.stage_entry(ticket, entry, Origin::Elsewhere)
            }
            Change::Remove { ticket, key, .. } => self.remove_key(ticket, &key),
            Change::Refusals { ticket, .. } => self.rejudge(ticket),
        }
    }

    /// Opens a collection from its configuration and what the storage loaded (FR-001;
    /// `specs/003-storage` FR-004): the configuration validated whole, every stored entry checked, and
    /// every one judged by the policy and the validator, those refused taken out in a first batch.
    /// Gives the core, and the signer for the driver to sign with.
    pub fn open(config: Config, loaded: Loaded) -> Result<(Core, Option<Box<dyn Signer>>), OpenError> {
        config.validate()?;
        let (state, clock, next_proof) = load_state(&config.id, loaded)?;
        let author = config.signer.as_ref().map(|signer| signer.public_key());
        let mut core = Core {
            id: config.id,
            policy: config.policy,
            validator: config.validator,
            author,
            bounds: Bounds { entries: u64::from(config.max_entries), bytes: config.max_bytes },
            page: usize::from(config.page),
            future_bound: config.future_bound.as_micros() as u64,
            held: state.clone(),
            ahead: state,
            clock,
            next_proof,
            flight: None,
            draft: Vec::new(),
            touched: BTreeSet::new(),
            signing: BTreeMap::new(),
            told: BTreeSet::new(),
            outputs: VecDeque::new(),
        };
        core.rejudge(None);
        Ok((core, config.signer))
    }

    /// The collection's identifier.
    pub fn id(&self) -> [u8; 32] {
        self.id
    }

    /// The copy's clock: the greatest stamp written or kept.
    pub fn clock(&self) -> Stamp {
        self.clock
    }

    /// Writes `value` under `key` (FR-006), the writer's clock giving `now`: the core asks for a
    /// signature ([`Output::Sign`]) or answers with the check that refused.
    pub fn write(&mut self, ticket: Ticket, key: &[u8], value: &[u8], now: Option<u64>) {
        match self.begin_write(ticket, key, value, now) {
            Ok(message) => self.emit(Output::Sign { ticket, message }),
            Err(error) => self.reply(ticket, Reply::Written(Err(error))),
        }
    }

    /// Gives the core the signer's answer for the write `ticket`.
    pub fn signed(&mut self, ticket: Ticket, signature: Result<[u8; 64], SignerError>) {
        let Some(unsigned) = self.signing.remove(&ticket) else {
            return;
        };
        match self.finish_write(unsigned, signature) {
            Ok(entry) => self.stage_entry(Some(ticket), entry, Origin::Write),
            Err(error) => self.reply(ticket, Reply::Written(Err(error))),
        }
    }

    /// Applies an entry that came from elsewhere (FR-008), the copy's clock giving `now`: checked on
    /// its own, then by the collection; the verdict comes as a reply, a kept one once it is stored.
    pub fn apply(&mut self, ticket: Ticket, bytes: &[u8], now: Option<u64>) {
        match entry::check(bytes, &self.id, now, self.future_bound) {
            Ok(entry) => self.stage_entry(Some(ticket), entry, Origin::Elsewhere),
            Err(refused) => {
                let reason = refused.error.to_string();
                let key = refused.error.key.clone();
                self.publish_refusal(crypto::digest(bytes), key.as_deref(), refused.check, &reason);
                self.reply(ticket, Reply::Verdict(Verdict::Refused { check: refused.check, reason }));
            }
        }
    }

    /// Judges an entry without keeping it (FR-009): the verdict [`Core::apply`] would give, and nothing
    /// held, published or stored changes.
    pub fn judge(&self, bytes: &[u8], now: Option<u64>) -> Verdict {
        let entry = match entry::check(bytes, &self.id, now, self.future_bound) {
            Ok(entry) => entry,
            Err(refused) => return Verdict::Refused { check: refused.check, reason: refused.error.to_string() },
        };
        match self.judge_kept(&entry) {
            Judgement::Refuse(check, reason) => Verdict::Refused { check, reason },
            Judgement::NotGreater(held) => Verdict::NotGreater { held },
            Judgement::Keep(_) => Verdict::Kept { winner: entry },
            Judgement::Equivocate(_, proof) => {
                let reason = entry.error(Operation::Compare, Cause::Equivocated { stamp: proof.stamp() }).to_string();
                Verdict::Refused { check: Check::Equivocation, reason }
            }
        }
    }

    /// Takes the entry of `key` out of the copy by a hard removal (FR-007): out of memory and out of
    /// the storage in one batch, nothing sent anywhere, the copy's clock kept.
    pub fn remove(&mut self, ticket: Ticket, key: &[u8]) {
        self.remove_key(ticket, key);
    }

    /// Judges every held entry again, the application having said its policy or its validator changed
    /// (FR-010).
    pub fn judge_again(&mut self, ticket: Ticket) {
        self.rejudge(Some(ticket));
    }

    /// Gives the core the storage's answer for the batch in flight: confirmed, its changes are held,
    /// answered and published; failed, they are answered with the cause, and what was gathered meanwhile
    /// is judged again against what is held.
    pub fn stored(&mut self, result: Result<(), StorageError>) {
        let Some(flight) = self.flight.take() else {
            return;
        };
        match result {
            Ok(()) => {
                for (key, entry) in flight.keys {
                    self.held.set(&key, entry);
                }
                self.held.proofs = flight.proofs;
                for change in flight.changes {
                    self.confirm(change);
                }
            }
            Err(error) => {
                let error = Arc::new(error);
                for change in flight.changes {
                    self.fail(change, &error);
                }
                self.ahead = self.held.clone();
                self.touched.clear();
                for change in mem::take(&mut self.draft) {
                    self.replay(change);
                }
            }
        }
        self.cut();
    }

    /// The entry `key` holds, as the storage confirmed it (FR-011).
    pub fn read(&self, key: &[u8]) -> Option<Entry> {
        self.held.entries.get(key).cloned()
    }

    /// One page of the keys under `prefix`, in the order of their bytes, starting at `from` when it
    /// is given (FR-011).
    pub fn list(&self, prefix: &[u8], from: Option<&[u8]>) -> Result<Page, ReadError> {
        if prefix.len() > MAX_KEY {
            return Err(ReadError::Prefix { collection: self.id, size: prefix.len(), max: MAX_KEY });
        }
        let start = match from {
            Some(from) if from > prefix => from.to_vec(),
            _ => prefix.to_vec(),
        };
        let mut page = Page { entries: Vec::new(), next: None };
        for (key, entry) in self.held.entries.range(start..) {
            if !key.starts_with(prefix) {
                break;
            }
            if page.entries.len() == self.page {
                page.next = Some(key.clone());
                break;
            }
            page.entries.push(entry.clone());
        }
        Ok(page)
    }

    /// How many keys hold an entry (FR-011).
    pub fn count(&self) -> u64 {
        self.held.entries.len() as u64
    }

    /// Every entry held, in the order of their keys: what a new subscriber sees first (FR-013).
    pub fn held(&self) -> Vec<Entry> {
        self.held.entries.values().cloned().collect()
    }

    /// Whether the core still waits on the storage or a signer: a driver that stops waits for it.
    pub fn busy(&self) -> bool {
        self.flight.is_some() || !self.draft.is_empty() || !self.signing.is_empty()
    }

    /// Takes what the core asks of its driver, in the order it asked.
    pub fn outputs(&mut self) -> Vec<Output> {
        self.outputs.drain(..).collect()
    }
}

impl fmt::Debug for Core {
    /// Names the collection and what it holds.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Core")
            .field("id", &short(&self.id))
            .field("held", &self.held.entries.len())
            .field("clock", &self.clock)
            .field("in flight", &self.flight.is_some())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
