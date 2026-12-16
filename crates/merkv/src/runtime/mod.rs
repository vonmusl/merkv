//! The driver on tokio (research R6): a [`Store`] is one copy — one storage on a thread of its own, one
//! clock, its collections —, and each [`Collection`] is a task that owns its [`Core`] and carries out
//! what the core asks: batches to the storage's thread one at a time, signatures on tokio's blocking
//! pool, replies to the callers, events to the subscribers. Nothing is answered, published or readable
//! before the storage confirmed it (`specs/003-storage` FR-002). The only module that names tokio
//! (constitution, Principle X).

mod writer;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

use tokio::sync::{mpsc, oneshot};

use crate::clock::Clock;
use crate::collection::{
    Config, Core, Event, JudgeError, OpenError, Output, Page, ReadError, RemoveError, Removed, Reply, SubscribeError, Ticket, Verdict, WriteError,
};
use crate::entry::Entry;
use crate::signer::{Signer, SignerError};
use crate::storage::{Storage, StorageError, StorageOperation};
use writer::Job;

/// The calls a collection's mailbox holds before a caller waits.
const MAILBOX: usize = 1_024;

/// The events a subscriber may leave unread before it is ended (research R8).
const SUBSCRIBER_QUEUE: usize = 1_024;

/// The signatures that may wait for the collection's task.
const SIGNED_QUEUE: usize = 64;

/// What a subscription says when its collection stopped.
const STOPPED: &str = "the collection stopped";

/// One call of a [`Collection`] handle, with where its answer goes.
enum Call {
    Write { key: Vec<u8>, value: Vec<u8>, answer: oneshot::Sender<Result<Entry, WriteError>> },
    Remove { key: Vec<u8>, answer: oneshot::Sender<Result<Removed, RemoveError>> },
    Apply { bytes: Vec<u8>, answer: oneshot::Sender<Verdict> },
    Judge { bytes: Vec<u8>, answer: oneshot::Sender<Verdict> },
    JudgeAgain { answer: oneshot::Sender<Result<Vec<Removed>, JudgeError>> },
    Read { key: Vec<u8>, answer: oneshot::Sender<Option<Entry>> },
    List { prefix: Vec<u8>, from: Option<Vec<u8>>, answer: oneshot::Sender<Result<Page, ReadError>> },
    Count { answer: oneshot::Sender<u64> },
    Subscribe { answer: oneshot::Sender<Subscription> },
}

/// A caller waiting for the core's reply.
enum Waiting {
    Write(oneshot::Sender<Result<Entry, WriteError>>),
    Remove(oneshot::Sender<Result<Removed, RemoveError>>),
    Verdict(oneshot::Sender<Verdict>),
    Judged(oneshot::Sender<Result<Vec<Removed>, JudgeError>>),
}

/// Gives the core's reply to the caller waiting for it; a caller that gave up is not told.
fn answer(waiting: Waiting, reply: Reply) {
    let _ = match (waiting, reply) {
        (Waiting::Write(to), Reply::Written(result)) => to.send(result).map_err(drop),
        (Waiting::Remove(to), Reply::Removed(result)) => to.send(result).map_err(drop),
        (Waiting::Verdict(to), Reply::Verdict(verdict)) => to.send(verdict).map_err(drop),
        (Waiting::Judged(to), Reply::Judged(result)) => to.send(result).map_err(drop),
        _ => Ok(()),
    };
}

/// A subscriber, as the collection's task holds it.
struct Subscriber {
    events: mpsc::Sender<Event>,
    ended: Option<oneshot::Sender<String>>,
}

/// The events of a collection, from a [`Collection::subscribe`] (FR-013): every entry held when it
/// began, as [`Event::Held`], then every change in the order the copy made them, until
/// [`Event::Ended`] says why it ended. A subscriber that leaves 1 024 events unread is ended.
pub struct Subscription {
    held: VecDeque<Entry>,
    events: mpsc::Receiver<Event>,
    ended: oneshot::Receiver<String>,
    done: bool,
}

impl Subscription {
    /// The next event, or none once [`Event::Ended`] was given.
    pub async fn next(&mut self) -> Option<Event> {
        if let Some(entry) = self.held.pop_front() {
            return Some(Event::Held(entry));
        }
        if self.done {
            return None;
        }
        if let Some(event) = self.events.recv().await {
            return Some(event);
        }
        self.done = true;
        let why = self.ended.try_recv().unwrap_or_else(|_| STOPPED.to_string());
        Some(Event::Ended { why })
    }
}

impl std::fmt::Debug for Subscription {
    /// Says how many held entries are still to come.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Subscription").field("held", &self.held.len()).field("done", &self.done).finish_non_exhaustive()
    }
}

/// The identifiers of the collections open on a copy, one of each at a time (FR-001).
type Open = Arc<Mutex<BTreeSet<[u8; 32]>>>;

/// A collection's claim on its identifier, given up when the collection's task ends — even by a
/// panic.
struct Claim {
    open: Open,
    id: [u8; 32],
}

impl Drop for Claim {
    /// Gives the identifier up.
    fn drop(&mut self) {
        if let Ok(mut open) = self.open.lock() {
            open.remove(&self.id);
        }
    }
}

/// A collection's task: its core and everything it needs to carry out what the core asks.
struct Task {
    core: Core,
    signer: Option<Arc<dyn Signer>>,
    clock: Arc<dyn Clock>,
    jobs: mpsc::Sender<Job>,
    signed: mpsc::Sender<(Ticket, Result<[u8; 64], SignerError>)>,
    waiting: BTreeMap<Ticket, Waiting>,
    subscribers: Vec<Subscriber>,
    storing: Option<oneshot::Receiver<Result<(), StorageError>>>,
    ticket: Ticket,
}

/// The failure of a batch whose storage thread is gone.
fn thread_gone(collection: [u8; 32]) -> StorageError {
    StorageError::failed(StorageOperation::Store, Some(collection), "the storage's thread has stopped")
}

impl Task {
    /// Gives `event` to every subscriber, ending one that has left its queue full.
    fn publish(&mut self, event: Event) {
        self.subscribers.retain_mut(|subscriber| match subscriber.events.try_send(event.clone()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => {
                let why = format!("the subscriber left {SUBSCRIBER_QUEUE} events unread, and fell behind");
                if let Some(ended) = subscriber.ended.take() {
                    let _ = ended.send(why);
                }
                false
            }
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
    }

    /// Has the signer sign `message` on tokio's blocking pool, the result coming back to the task.
    fn sign(&self, ticket: Ticket, message: Vec<u8>) {
        let Some(signer) = self.signer.clone() else {
            return;
        };
        let signed = self.signed.clone();
        tokio::task::spawn_blocking(move || {
            let signature = signer.sign(&message);
            let _ = signed.blocking_send((ticket, signature));
        });
    }

    /// Hands a batch to the storage's thread; a thread that is gone fails it at once.
    async fn store(&mut self, batch: crate::storage::Batch) {
        let collection = batch.collection;
        let (answer, stored) = oneshot::channel();
        if self.jobs.send(Job::Store { batch, answer }).await.is_err() {
            self.core.stored(Err(thread_gone(collection)));
            return;
        }
        self.storing = Some(stored);
    }

    /// Carries out everything the core asks, until it asks nothing.
    async fn drain(&mut self) {
        loop {
            let outputs = self.core.outputs();
            if outputs.is_empty() {
                return;
            }
            for output in outputs {
                match output {
                    Output::Store(batch) => self.store(batch).await,
                    Output::Sign { ticket, message } => self.sign(ticket, message),
                    Output::Reply { ticket, reply } => {
                        if let Some(waiting) = self.waiting.remove(&ticket) {
                            answer(waiting, reply);
                        }
                    }
                    Output::Publish(event) => self.publish(event),
                }
            }
        }
    }

    /// Opens a subscription: the held entries taken now, under the task, so nothing slips between them
    /// and the changes that follow.
    fn subscribe(&mut self) -> Subscription {
        let (sender, events) = mpsc::channel(SUBSCRIBER_QUEUE);
        let (ended_sender, ended) = oneshot::channel();
        self.subscribers.push(Subscriber { events: sender, ended: Some(ended_sender) });
        Subscription { held: self.core.held().into(), events, ended, done: false }
    }

    /// Takes the next ticket.
    fn next_ticket(&mut self) -> Ticket {
        self.ticket += 1;
        self.ticket
    }

    /// Hands a call to the core, or answers it at once when it changes nothing.
    fn take(&mut self, call: Call) {
        let now = self.clock.now();
        match call {
            Call::Write { key, value, answer } => {
                let ticket = self.next_ticket();
                self.waiting.insert(ticket, Waiting::Write(answer));
                self.core.write(ticket, &key, &value, now);
            }
            Call::Remove { key, answer } => {
                let ticket = self.next_ticket();
                self.waiting.insert(ticket, Waiting::Remove(answer));
                self.core.remove(ticket, &key);
            }
            Call::Apply { bytes, answer } => {
                let ticket = self.next_ticket();
                self.waiting.insert(ticket, Waiting::Verdict(answer));
                self.core.apply(ticket, &bytes, now);
            }
            Call::JudgeAgain { answer } => {
                let ticket = self.next_ticket();
                self.waiting.insert(ticket, Waiting::Judged(answer));
                self.core.judge_again(ticket);
            }
            Call::Judge { bytes, answer } => {
                let _ = answer.send(self.core.judge(&bytes, now));
            }
            Call::Read { key, answer } => {
                let _ = answer.send(self.core.read(&key));
            }
            Call::List { prefix, from, answer } => {
                let _ = answer.send(self.core.list(&prefix, from.as_deref()));
            }
            Call::Count { answer } => {
                let _ = answer.send(self.core.count());
            }
            Call::Subscribe { answer } => {
                let _ = answer.send(self.subscribe());
            }
        }
    }
}

/// Waits for the batch in flight, if there is one; never ready otherwise.
async fn stored(storing: &mut Option<oneshot::Receiver<Result<(), StorageError>>>, collection: [u8; 32]) -> Result<(), StorageError> {
    match storing.as_mut() {
        Some(receiver) => receiver.await.unwrap_or_else(|_| Err(thread_gone(collection))),
        None => std::future::pending().await,
    }
}

/// A collection's task: calls, signatures and the storage's answers taken one at a time, until every
/// handle is gone and nothing is left in flight.
async fn run(mut task: Task, mut calls: mpsc::Receiver<Call>, mut signed: mpsc::Receiver<(Ticket, Result<[u8; 64], SignerError>)>, claim: Claim) {
    let id = task.core.id();
    let mut accepting = true;
    loop {
        task.drain().await;
        if !accepting && !task.core.busy() && task.storing.is_none() {
            break;
        }
        let mut storing = task.storing.take();
        tokio::select! {
            call = calls.recv(), if accepting => match call {
                Some(call) => task.take(call),
                None => accepting = false,
            },
            Some((ticket, signature)) = signed.recv() => task.core.signed(ticket, signature),
            result = stored(&mut storing, id) => {
                storing = None;
                task.core.stored(result);
            }
        }
        task.storing = storing;
    }
    drop(claim);
}

/// One copy: one storage on a thread of its own, one clock, and its collections, one of each
/// identifier at a time.
pub struct Store {
    jobs: mpsc::Sender<Job>,
    done: oneshot::Receiver<()>,
    clock: Arc<dyn Clock>,
    open: Open,
}

impl Store {
    /// Claims `id` for a collection opening, refusing one open already.
    fn claim(&self, id: [u8; 32]) -> Result<Claim, OpenError> {
        let mut open = self.open.lock().map_err(|_| OpenError::Stopped { collection: id })?;
        if !open.insert(id) {
            return Err(OpenError::AlreadyOpen { collection: id });
        }
        Ok(Claim { open: self.open.clone(), id })
    }

    /// Opens the copy over `storage`, which a thread of its own now owns, with `clock` for its writes.
    pub async fn open(storage: impl Storage, clock: impl Clock) -> Result<Store, OpenError> {
        let (jobs, done) = writer::start(Box::new(storage)).map_err(|source| OpenError::Thread { source })?;
        Ok(Store { jobs, done, clock: Arc::new(clock), open: Arc::default() })
    }

    /// Closes the copy: waits until every handle of every collection is gone and its work is done, then
    /// until the storage is dropped — a file closed, its lock released. Whoever still holds a handle
    /// keeps the copy open.
    pub async fn close(self) {
        let Store { jobs, done, .. } = self;
        drop(jobs);
        let _ = done.await;
    }

    /// Opens the collection `config` names (FR-001): the configuration validated whole, the collection
    /// loaded and checked, its task started. Refused while the same collection is open on this copy.
    pub async fn collection(&self, config: Config) -> Result<Collection, OpenError> {
        config.validate()?;
        let id = config.id;
        let claim = self.claim(id)?;
        let (answer, loaded) = oneshot::channel();
        let stopped = || OpenError::Stopped { collection: id };
        self.jobs.send(Job::Load { collection: id, answer }).await.map_err(|_| stopped())?;
        let loaded = loaded.await.map_err(|_| stopped())?.map_err(|source| OpenError::Storage { collection: id, source })?;
        let (core, signer) = Core::open(config, loaded)?;
        let (calls_sender, calls) = mpsc::channel(MAILBOX);
        let (signed_sender, signed) = mpsc::channel(SIGNED_QUEUE);
        let task = Task {
            core,
            signer: signer.map(Arc::from),
            clock: self.clock.clone(),
            jobs: self.jobs.clone(),
            signed: signed_sender,
            waiting: BTreeMap::new(),
            subscribers: Vec::new(),
            storing: None,
            ticket: 0,
        };
        tokio::spawn(run(task, calls, signed, claim));
        Ok(Collection { id, calls: calls_sender })
    }
}

impl std::fmt::Debug for Store {
    /// Names the collections open.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let open = self.open.lock().map(|open| open.len()).unwrap_or(0);
        f.debug_struct("Store").field("collections", &open).finish_non_exhaustive()
    }
}

/// A handle on an open collection; cheap to clone. The collection closes once every handle is gone and
/// what is in flight is done.
#[derive(Clone)]
pub struct Collection {
    id: [u8; 32],
    calls: mpsc::Sender<Call>,
}

impl Collection {
    /// Sends a call and waits for its answer; none when the collection has stopped.
    async fn ask<T>(&self, call: impl FnOnce(oneshot::Sender<T>) -> Call) -> Option<T> {
        let (sender, answer) = oneshot::channel();
        self.calls.send(call(sender)).await.ok()?;
        answer.await.ok()
    }

    /// The collection's identifier.
    pub fn id(&self) -> [u8; 32] {
        self.id
    }

    /// Writes `value` under `key`, signed by the collection's signer (002 FR-006): answered once the
    /// entry is stored.
    pub async fn write(&self, key: &[u8], value: &[u8]) -> Result<Entry, WriteError> {
        let (key, value) = (key.to_vec(), value.to_vec());
        let stopped = WriteError::Stopped { collection: self.id };
        self.ask(|answer| Call::Write { key, value, answer }).await.unwrap_or(Err(stopped))
    }

    /// Takes the entry of `key` out of this copy (FR-007): out of memory and the storage, nothing sent
    /// anywhere.
    pub async fn remove(&self, key: &[u8]) -> Result<Removed, RemoveError> {
        let key = key.to_vec();
        let stopped = RemoveError::Stopped { collection: self.id };
        self.ask(|answer| Call::Remove { key, answer }).await.unwrap_or(Err(stopped))
    }

    /// Applies an entry from elsewhere (FR-008), answered once it is stored or refused.
    pub async fn apply(&self, encoded: &[u8]) -> Verdict {
        let bytes = encoded.to_vec();
        let stopped = Verdict::Failed { reason: STOPPED.to_string() };
        self.ask(|answer| Call::Apply { bytes, answer }).await.unwrap_or(stopped)
    }

    /// Judges an entry without keeping it (FR-009): the verdict [`Collection::apply`] would give.
    pub async fn judge(&self, encoded: &[u8]) -> Verdict {
        let bytes = encoded.to_vec();
        let stopped = Verdict::Failed { reason: STOPPED.to_string() };
        self.ask(|answer| Call::Judge { bytes, answer }).await.unwrap_or(stopped)
    }

    /// Judges every held entry again, the policy or the validator having changed (FR-010).
    pub async fn judge_again(&self) -> Result<Vec<Removed>, JudgeError> {
        let stopped = JudgeError::Stopped { collection: self.id };
        self.ask(|answer| Call::JudgeAgain { answer }).await.unwrap_or(Err(stopped))
    }

    /// The entry `key` holds (FR-011).
    pub async fn read(&self, key: &[u8]) -> Result<Option<Entry>, ReadError> {
        let key = key.to_vec();
        self.ask(|answer| Call::Read { key, answer }).await.ok_or(ReadError::Stopped { collection: self.id })
    }

    /// One page of the keys under `prefix`, from `from` when it is given (FR-011).
    pub async fn list(&self, prefix: &[u8], from: Option<&[u8]>) -> Result<Page, ReadError> {
        let (prefix, from) = (prefix.to_vec(), from.map(<[u8]>::to_vec));
        let stopped = ReadError::Stopped { collection: self.id };
        self.ask(|answer| Call::List { prefix, from, answer }).await.unwrap_or(Err(stopped))
    }

    /// How many keys hold an entry (FR-011).
    pub async fn count(&self) -> Result<u64, ReadError> {
        self.ask(|answer| Call::Count { answer }).await.ok_or(ReadError::Stopped { collection: self.id })
    }

    /// Subscribes to the collection's events (FR-013).
    pub async fn subscribe(&self) -> Result<Subscription, SubscribeError> {
        self.ask(|answer| Call::Subscribe { answer }).await.ok_or(SubscribeError::Stopped { collection: self.id })
    }
}

impl std::fmt::Debug for Collection {
    /// Names the collection.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Collection").field("id", &crate::short(&self.id)).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
