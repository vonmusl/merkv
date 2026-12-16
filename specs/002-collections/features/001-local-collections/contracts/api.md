# Contract: merkv's Public Interface, Step 0.1

**Specifications**: [001-entries](../../../../001-entries/spec.md), [002-collections](../../../spec.md),
[003-storage](../../../../003-storage/spec.md) · **Data model**: [data-model.md](../data-model.md)

What an application sees of the crate `merkv`. No third-party type appears in any signature
(Principle X). Signatures are indicative; names and shapes are binding.

## The store and its collections (feature `tokio`)

```rust
pub struct Store;              // one copy: one storage, one clock, its collections
impl Store {
    pub async fn open(storage: impl Storage, clock: impl Clock) -> Result<Store, OpenError>;
    pub async fn collection(&self, config: Config) -> Result<Collection, OpenError>;
    pub async fn close(self);  // waits for every handle to go and its work to end, then drops the storage
}

pub struct Collection;         // a handle; cheap to clone
impl Collection {
    pub async fn write(&self, key: &[u8], value: &[u8]) -> Result<Entry, WriteError>;   // 002 FR-006
    pub async fn remove(&self, key: &[u8]) -> Result<Removed, RemoveError>;            // FR-007, hard
    pub async fn apply(&self, encoded: &[u8]) -> Verdict;                              // FR-008
    pub async fn judge(&self, encoded: &[u8]) -> Verdict;                              // FR-009
    pub async fn judge_again(&self) -> Result<Vec<Removed>, JudgeError>;               // FR-010
    pub async fn read(&self, key: &[u8]) -> Result<Option<Entry>, ReadError>;          // FR-011
    pub async fn list(&self, prefix: &[u8], from: Option<&[u8]>) -> Result<Page, ReadError>;
    pub async fn count(&self) -> Result<u64, ReadError>;
    pub async fn subscribe(&self) -> Result<Subscription, SubscribeError>;             // FR-013
}

pub enum Verdict { Kept { winner: Entry }, NotGreater { held: Entry }, Refused { check: Check, reason: String }, Failed { reason: String } }
pub enum Removed { Taken(Entry), Nothing }   // a key held, or nothing to take
pub struct Page { pub entries: Vec<Entry>, pub next: Option<Vec<u8>> }
pub struct Subscription;       // `async fn next(&mut self) -> Option<Event>`; ends with `Event::Ended`
```

## The entry

```rust
pub struct Entry;              // read-only accessors
impl Entry {
    pub fn collection(&self) -> &[u8; 32];
    pub fn key(&self) -> &[u8];
    pub fn value(&self) -> &[u8];
    pub fn author(&self) -> &[u8; 32];
    pub fn stamp(&self) -> Stamp;            // time in µs since 1970, counter
    pub fn digest(&self) -> [u8; 32];
    pub fn encoded(&self) -> &[u8];          // the canonical bytes
    pub fn view(&self) -> View<'_>;
}
pub struct View<'a>;           // an entry's fields — collection, key, value, author, stamp —, signed or not yet
```

## What the application plugs in

```rust
pub trait Clock: Send + Sync + 'static { fn now(&self) -> Option<u64>; }   // µs since 1970, or none
pub struct SystemClock;        // none before 2026-01-01

pub trait Signer: Send + Sync + 'static {
    fn public_key(&self) -> [u8; 32];
    fn sign(&self, message: &[u8]) -> Result<[u8; 64], SignerError>;
}
pub struct KeySigner;          // over a 32-byte Ed25519 secret; zeroized on drop

pub trait WriterPolicy: Send + Sync + 'static {
    fn allows(&self, author: &[u8; 32], key: &[u8]) -> Result<(), Refusal>;
}
pub enum Policy { None, OwnKey, Authors(Vec<Grant>), Function(Box<dyn Fn(&[u8; 32], &[u8]) -> Result<(), Refusal> + Send + Sync>) }

pub trait Validator: Send + Sync + 'static {
    fn validates(&self, entry: &View<'_>) -> Result<(), Refusal>;   // the entry's fields: a write is judged before it is signed
}

pub trait Storage: Send + 'static {
    fn load(&mut self, collection: &[u8; 32]) -> Result<Loaded, StorageError>;
    fn store(&mut self, batch: Batch) -> Result<(), StorageError>;   // returns once durable
}
pub struct MemoryStorage;
pub struct DiskStorage;        // feature `disk`; `DiskStorage::open(path)`
```

## Without tokio

With the `tokio` feature off, `collection::Core` is public: the application drives it, feeding it
calls, entries, the time and the storage's results, and carrying out the batches, the signing and the
events it gives back. Its interface is the same state machine `runtime` drives.

## Errors

Every error is an enum of its module, with the operation, the collection and key where known, the
cause as its source, and the limit or value (Principle XI): `OpenError`, `WriteError`, `RemoveError`,
`JudgeError`, `ReadError`, `SubscribeError`, `SignerError`, `StorageError`, and `entry::Error` inside a
refusal. Two variants answer what only the driver meets: `WriteError::Superseded`, a newer entry of the
key kept while the write was being signed, and `OpenError::Thread`, the storage's thread not started.
`Verdict::Failed` is the verdict of an entry whose batch the storage failed (`specs/003-storage`,
FR-002), or whose collection stopped.
