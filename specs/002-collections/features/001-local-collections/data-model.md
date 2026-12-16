# Data Model: Local Collections

**Plan**: [plan.md](plan.md) · **Specifications**: [001-entries](../../../001-entries/spec.md),
[002-collections](../../spec.md), [003-storage](../../../003-storage/spec.md)

Names are the Rust types the plan introduces; sizes and bounds are the specifications'.

---

## Entry (`entry::Entry`)

| Field | Type | Bound | From |
|---|---|---|---|
| `version` | `u8` | `1` | 001 *The entry* |
| `collection` | `CollectionId([u8; 32])` | 32 bytes | 001 FR-001 |
| `key` | `Key(Vec<u8>)` | 1–256 bytes | 001 FR-001 |
| `author` | `Author([u8; 32])` | an Ed25519 public key | 001 FR-003 |
| `stamp` | `Stamp { time: u64, counter: u32 }` | time in µs since 1970 | 001 FR-007 |
| `value` | `Value(Vec<u8>)` | 0–65 536 bytes | 001 FR-001 |
| `signature` | `[u8; 64]` | Ed25519 | 001 FR-003 |

The names of the types are descriptive: the code gives the identifier, the author and the digest as
`[u8; 32]`, the key and the value as `Vec<u8>` and `&[u8]`, the entry's view as `entry::View`, and the
version as the constant `entry::VERSION`, as [contracts/api.md](contracts/api.md) does.

Derived, never stored apart: the **digest** (`Digest([u8; 32])`, BLAKE3 under
`merkv-entry-digest-v1` over the whole encoding) and the **encoding** itself (at most 66 KiB).

**Order** (`Ord for Entry`): `(stamp.time, stamp.counter, author, digest)`, compared field by field,
bytes in their order. **Merge**: the greater is kept; an identical one changes nothing.

**Validation** (001 FR-012, in this order, the first failure refusing): sizes and fields → canonical
encoding → collection → future bound (only when the copy has a clock) → strict signature → proofs held.

## Copy's clock (`entry::Clock` state in the core)

`Stamp` — the greatest stamp written or kept in a collection. It moves on every write (when the write
is stamped) and on every entry kept; it never moves back, not on a hard removal, not on a failed batch.
It travels in every batch and is loaded with the collection.

**Next stamp** (001 FR-007): `time = max(writer clock or 0, clock.time)`; `counter = 0` if `time >
clock.time`, else `clock.counter + 1`; on counter overflow, `time + 1` and `counter = 0`.

## Proof of equivocation (`entry::Proof`)

Two entries, same collection, key, author and stamp, different digests. At most 64 per collection, the
oldest leaving first (001 *Limits*). While held, every entry of that author for that key with a stamp
not greater than the proof's is refused (001 FR-011).

## Collection configuration (`collection::Config`)

| Field | Type | Bound | Default |
|---|---|---|---|
| `id` | `CollectionId` | 32 bytes | — (required) |
| `policy` | `Box<dyn WriterPolicy>` | — | `Policy::None` |
| `validator` | `Option<Box<dyn Validator>>` | — | none: every value accepted |
| `signer` | `Option<Box<dyn Signer>>` | — | none: read-only |
| `max_entries` | `u32` | 1–1 048 576 | 4 096 |
| `max_bytes` | `u64` | up to 4 GiB | 16 MiB |
| `page` | `u16` | 1–4 096 | 256 |
| `future_bound` | `Duration` | 0–3 600 s | 300 s |

Validated whole before anything opens; the first option out of range is named with its value and
bound (002 FR-001).

## Policies and validators (`policy`)

- `WriterPolicy::allows(&self, author: &Author, key: &Key) -> Result<(), Refusal>` — shipped: `None`
  (refuses all), `OwnKey` (the key begins with the author's 32 bytes), `Authors` (a set, each on every
  key or under a prefix), `Function` (a closure).
- `Validator::validates(&self, entry: &EntryView) -> Result<(), Refusal>` — the whole entry: key,
  value, author, stamp (002 FR-004).
- `Refusal { reason: String }`. A policy or validator that panics, or returns an error, has refused.

## Signer (`signer`)

`Signer::public_key(&self) -> Author`; `Signer::sign(&self, message: &[u8]) -> Result<[u8; 64],
SignerError>`. Shipped: `KeySigner`, over a 32-byte Ed25519 secret the application hands in, zeroized
on drop. merkv hands a signer only `merkv-entry-v1`, a zero byte and an entry's signed bytes.

## Verdict (`collection::Verdict`)

`Kept { winner: Entry }` · `NotGreater { held: Entry }` · `Refused { check: Check, reason: String }` ·
`Failed { reason: String }` — judged to be kept, but the storage failed the batch that held it
(`specs/003-storage`, FR-002), or the collection stopped.
`Check` names the check that failed: size, encoding, collection, future, signature, equivocation,
policy, validator, bound.

## Events (`collection::Event`)

`Held(Entry)` (the first events of a subscription), `Kept { entry, replaced: Option<Entry> }`,
`Removed { key, entry, why: Removal }` with `Removal::Asked` or `Removal::Refused { check, reason }`,
`Refused { entry_digest, check, reason }`, `Equivocation(Proof)`, `Ended { why }` (the subscription's
last).

## Batch and storage (`storage`)

| Type | Holds |
|---|---|
| `Batch` | `collection`; `keep: Vec<(Key, Bytes)>` — canonical encodings; `drop: Vec<Key>`; `proofs_add`, `proofs_drop`; `clock: Stamp` |
| `Loaded` | every stored entry's encoding, the proofs, the clock — or nothing, for a new collection |
| `Storage` | `load(&mut self, &CollectionId) -> Result<Loaded, StorageError>`; `store(&mut self, Batch) -> Result<(), StorageError>`, returning once durable |

## The life of a change (in the core)

```text
asked / arrived ──judge──▶ refused (verdict given, event published)
       │
       ▼
   gathered (judged against the state the batch in flight will leave)
       │ the batch in flight confirmed
       ▼
   in flight ──confirmed──▶ held (verdict *kept* given, event published, reads see it)
       │
       └──failed──▶ failed (reply with the storage's cause; nothing published);
                    the gathered changes are judged again against what is held
```

A write enters as *stamped* (the stamp taken, the bytes given out to sign) and becomes *gathered* once
signed; a signer that fails releases nothing, and the stamp is not reused.
