---

description: "Task list of step 0.1, local collections"
---

# Tasks: Local Collections

**Input**: the design documents in `specs/002-collections/` — [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md) — and the
specifications [001-entries](../../../001-entries/spec.md), [002-collections](../../spec.md) and
[003-storage](../../../003-storage/spec.md)

**Prerequisites**: plan.md, the three spec.md, research.md, data-model.md, contracts/

**Tests**: the native tests and the contracts in `tests/contracts/` are part of the delivery. A requirement ends as `no test` only when its task says why it cannot be tested without a real network or board.

**Organization**: tasks are grouped by user story, so that each story can be implemented and verified on its own. Three specifications share this feature, so a story's label names its domain: **E** for `specs/001-entries`, **C** for `specs/002-collections`, **S** for `specs/003-storage` — `[E-US1]` is User Story 1 of 001-entries.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency)
- **[Story]**: the user story the task belongs to (E-US1, C-US1, S-US1...)
- Every description carries the exact file path

## Path Conventions

- **Code**: `crates/merkv/src/<module>/` — the module map is in `docs/organization.md`
- **Native tests**: in the module itself (`#[cfg(test)]`) or in `crates/merkv/tests/<suite>.rs`; what needs the file system or a child process runs in the test container
- **Contracts**: `tests/contracts/<contract>.sh`, run by `tests/run.sh`
- **Formats**: the entry carries `version = 1`; the file carries format version `1` (`merkv.format`); nothing older exists, so another version is refused, naming it
- **Documentation**: `docs/`, one document per module
- **Wrapping** (Principle X): `ed25519-dalek` and `blake3` named only in `crypto.rs`, `redb` only in `storage/disk.rs`, `tokio` only in `runtime/` (and `collection/events.rs` only if the subscription type needs it — prefer a runtime-owned channel); checked by `tests/contracts/wrapped-libraries.sh`

---

## Phase 1: Setup

**Purpose**: the workspace, the crate and the contracts the code brings (plan, *Technical Context*; research R1, R11)

- [X] T001 Create the workspace `Cargo.toml` (one member `crates/merkv`, edition 2024, `rust-version` the image's Rust 1.97, `[workspace.lints]` as cygnus's, release and dev profiles) and `crates/merkv/Cargo.toml` with features `default = ["disk", "tokio"]`, `disk = ["dep:redb"]`, `tokio = ["dep:tokio"]`, and the six direct dependencies of the plan, each with its reason as a comment: `ed25519-dalek` 3 (`zeroize`), `blake3` 1.8 (`std`), `redb` 5.0.1 (optional), `tokio` 1.48 (`rt`, `sync`, `macros`; optional), `thiserror` 2, `zeroize` 1.9
- [X] T002 Create `crates/merkv/src/lib.rs` declaring the modules `entry`, `encoding`, `crypto`, `clock`, `signer`, `policy`, `collection` (with `bounds`, `events`), `storage` (with `memory`, `disk` behind `disk`) and `runtime` (behind `tokio`), re-exporting only the public surface of `contracts/api.md`; `#![forbid(unsafe_code)]`
- [X] T003 Wire the spec-format twin as a test of the crate: `[[test]] name = "spec_format"`, `path = "../../tests/spec_format.rs"` in `crates/merkv/Cargo.toml`, as cygnus does
- [X] T004 [P] Adapt cygnus's `tests/contracts/cargo-deps.sh` into `tests/contracts/cargo-deps.sh`: the closed list `ed25519-dalek blake3 redb tokio thiserror zeroize`, no dev-dependency unless listed, no git/path/registry source, no `[patch]` or `[replace]`, no random-number crate; the lock ceiling measured after the first build (T006) and written with its reason; with its fixtures `tests/fixtures/cargo-deps/{good,bad}` and `bad.expect`
- [X] T005 [P] Adapt cygnus's `tests/contracts/wrapped-libraries.sh` into `tests/contracts/wrapped-libraries.sh` with the wrapping rules above, and its fixtures under `tests/fixtures/wrapped-libraries/`
- [X] T006 Run `mise run check` once to make the lock; set the ceiling of `tests/contracts/cargo-deps.sh` to the count measured; run `sh tests/run.sh contracts`
- [X] T007 [P] Add every new file and folder to `docs/organization.md`

**Checkpoint**: the crate compiles empty; the contracts pass

---

## Phase 2: Foundation (blocks the stories)

**Purpose**: the entry as a value — its fields, its one encoding, its signature and digest — and the storage interface every collection needs

**⚠️ CRITICAL**: no story starts before this phase ends

### Tests first

- [X] T008 [P] Encoding vectors in `crates/merkv/src/encoding.rs` (`#[cfg(test)]`): the RFC 8949 Appendix A examples for unsigned integers, byte strings and arrays, both ways; a non-shortest form of every head refused; an indefinite length, a tag, a float, a simple value, a negative integer, a text string and a map each refused, naming the offset (contracts/entry-encoding.md, *What the decoder refuses*)
- [X] T009 [P] Entry vectors in `crates/merkv/src/entry.rs` (`#[cfg(test)]`): an entry signed with a fixed throwaway key, its bytes and its digest written out; decode(encode(e)) = e; one byte changed anywhere refused by the signature or the decoder

### Implementation

- [X] T010 [P] The entry's types in `crates/merkv/src/entry.rs` — "`version` `u8` `1`"; "`collection` `CollectionId([u8; 32])` 32 bytes"; "`key` `Key(Vec<u8>)` 1–256 bytes"; "`author` `Author([u8; 32])` an Ed25519 public key"; "`stamp` `Stamp { time: u64, counter: u32 }` time in µs since 1970"; "`value` `Value(Vec<u8>)` 0–65 536 bytes"; "`signature` `[u8; 64]` Ed25519"; the digest `Digest([u8; 32])`; no kind, no removal mark, no lifetime (001 FR-001, FR-010); the read-only accessors of contracts/api.md *The entry*
- [X] T011 [P] The canonical encoder and strict decoder in `crates/merkv/src/encoding.rs`: the definite array of eight items, head `0x88`, in the table's order and major types; the signed bytes as `merkv-entry-v1`, a zero byte and the seven-item array, head `0x87`; "more than 66 KiB in all — checked before decoding a single head"; any byte after the eighth item refused (001 FR-002)
- [X] T012 [P] The wrapped cryptography in `crates/merkv/src/crypto.rs`: Ed25519 signing and strict verification with `ed25519-dalek` 3 (`verify_strict`: the scalar below the group order, the key a valid point not of small order) under `merkv-entry-v1` and a zero byte; the digest as BLAKE3 in key-derivation mode under `merkv-entry-digest-v1` over the whole encoding (001 FR-003, FR-004); nothing of either crate in a public signature
- [X] T013 The entry's assembly in `crates/merkv/src/entry.rs`: `Entry::decode` (bounds, then encoding), `Entry::verify`, `Entry::digest`, the signed bytes for a signer; the module's error `entry::Error` with the operation — encode, decode, sign, verify, stamp, compare —, the collection, key and author where known, the cause and the limit or value (001 FR-013) (depends on T010–T012)
- [X] T014 [P] The clock interface in `crates/merkv/src/clock.rs`: `trait Clock: Send + Sync + 'static { fn now(&self) -> Option<u64>; }` in µs since 1970; `SystemClock`, giving none before 2026-01-01 (research R5)
- [X] T015 [P] The storage interface in `crates/merkv/src/storage/mod.rs`: `Batch` — "`collection`; `keep: Vec<(Key, Bytes)>` — canonical encodings; `drop: Vec<Key>`; `proofs_add`, `proofs_drop`; `clock: Stamp`"; `Loaded` — "every stored entry's encoding, the proofs, the clock — or nothing, for a new collection"; `trait Storage: Send + 'static` with `load` and `store`, `store` "returning once durable"; `StorageError` with the operation — open, load, store, close —, the collection and key where known, the storage's own error as its source (003 FR-001, FR-008)
- [X] T016 [P] The in-memory storage in `crates/merkv/src/storage/memory.rs`: keeps what it is given while the program runs, and nothing after (003 FR-005)
- [X] T017 [P] Document `docs/entry.md`, `docs/encoding.md`, `docs/crypto.md`, `docs/clock.md` and the interface part of `docs/storage.md`

**Checkpoint**: an entry can be made, encoded, signed, decoded and verified; a storage can be implemented

---

## Phase 3: User Story E-US1 - Every copy picks the same winner (Priority: P1) 🎯 MVP

**Goal**: one order and one merge, so that any copies that saw the same entries keep the same ones (001 FR-005, FR-006)

**Independent Test**: random entries from eight authors on sixteen keys, applied to fresh copies in a thousand random orders with repeats, leave the same winner for every key (001 SC-001)

### Tests for E-US1

- [X] T018 [P] [E-US1] Convergence test in `crates/merkv/src/entry.rs` (`#[cfg(test)]`): eight throwaway authors, sixteen keys, a thousand orders with repeats from a seeded generator of the test's own — no property-testing package (research R10)
- [X] T019 [P] [E-US1] Order test in `crates/merkv/src/entry.rs`: time, then counter, then author, then digest, each as unsigned bytes; an identical entry changes nothing

### Implementation for E-US1

- [X] T020 [E-US1] `Ord for Entry` as "`(stamp.time, stamp.counter, author, digest)`, compared field by field, bytes in their order", and the merge "the greater is kept; an identical one changes nothing", in `crates/merkv/src/entry.rs`

**Checkpoint**: E-US1 verified on its own

---

## Phase 4: User Story E-US2 - A write after seeing another wins over it, clock or no clock (Priority: P1)

**Goal**: the copy's clock and the stamp of a write (001 FR-007, FR-008)

**Independent Test**: on a copy with no clock, and on one an hour behind, a write after an entry stamped ahead wins (001 SC-002)

### Tests for E-US2

- [X] T021 [P] [E-US2] Stamp tests in `crates/merkv/src/entry.rs`: no clock; a clock an hour behind; a clock ahead; two writes in one microsecond; the counter's overflow; the copy's clock never moving back

### Implementation for E-US2

- [X] T022 [E-US2] The next stamp in `crates/merkv/src/entry.rs`: "`time = max(writer clock or 0, clock.time)`; `counter = 0` if `time > clock.time`, else `clock.counter + 1`; on counter overflow, `time + 1` and `counter = 0`"; the copy's clock moved by every write and every entry kept, never back; no clock read to decide a winner

**Checkpoint**: E-US1 and E-US2 verified, each on its own

---

## Phase 5: User Story E-US3 - Only well-formed, signed entries count (Priority: P1)

**Goal**: every check of an entry on its own, in the order of 001 FR-012, refusing at the first failure (001 FR-001, FR-009, FR-012)

**Independent Test**: tampered, oversized, non-canonical, foreign and far-future entries are each refused before they are kept, the check named (001 SC-003); a form and signature checked in under 1 ms on this board (001 SC-004)

### Tests for E-US3

- [X] T023 [P] [E-US3] Refusal tests in `crates/merkv/src/entry.rs`: one case per check, each with a throwaway key, each naming its check; an entry far in the future refused and then taken once the clock has caught up; the cheaper check refusing first when two fail
- [X] T024 [P] [E-US3] Timing test in `crates/merkv/src/entry.rs`: checking the form and signature of the largest entry under 1 ms in a release-profile run, reported, not asserted in debug

### Implementation for E-US3

- [X] T025 [E-US3] `entry::check` in `crates/merkv/src/entry.rs`: "sizes and fields → canonical encoding → collection → future bound (only when the copy has a clock) → strict signature → proofs held"; the future bound "0–3 600 s", default "300 s"

**Checkpoint**: an entry is judged on its own exactly as 001 says

---

## Phase 6: User Story C-US1 - A device writes and reads its own settings (Priority: P1)

**Goal**: a collection opened from typed configuration, a signer, writes, reads, pages, counts and hard removals, driven on tokio, every change kept only once the storage confirmed it (002 FR-001, FR-005, FR-006, FR-007, FR-011, FR-015; 003 FR-002)

**Independent Test**: on the in-memory storage with a throwaway key, write `net/mtu` = `1280`, read it with its author and stamp, remove it, read it absent; a write and a read each under 1 ms (002 SC-001)

### Tests for C-US1

- [X] T026 [P] [C-US1] Core tests in `crates/merkv/src/collection/mod.rs`: write then read; list a prefix one page at a time, each page saying where the next starts; count; remove, then read absent; a configuration out of range refused naming the option, its value and its bound; a read-only collection (no signer) refusing a write; a signer that fails releasing nothing and not reusing the stamp
- [X] T027 [P] [C-US1] Runtime tests in `crates/merkv/src/runtime/mod.rs`: the same scenario through `Store` and `Collection`; a storage that fails a batch leaving the collection as before, the change reported failed with the cause, nothing published (003 FR-002); the changes gathered while a batch is in flight stored together in the next

### Implementation for C-US1

- [X] T028 [P] [C-US1] The signer in `crates/merkv/src/signer.rs`: `trait Signer` with `public_key` and `sign`; `KeySigner` over a 32-byte Ed25519 secret the application hands in, "zeroized on drop", making no key; `SignerError`; a signer handed only `merkv-entry-v1`, a zero byte and an entry's signed bytes (002 FR-005)
- [X] T029 [P] [C-US1] The configuration in `crates/merkv/src/collection/mod.rs`: `Config` — "`id` `CollectionId` 32 bytes — (required)"; "`policy` `Box<dyn WriterPolicy>` default `Policy::None`"; "`validator` `Option<Box<dyn Validator>>` default none: every value accepted"; "`signer` `Option<Box<dyn Signer>>` default none: read-only"; "`max_entries` `u32` 1–1 048 576, default 4 096"; "`max_bytes` `u64` up to 4 GiB, default 16 MiB"; "`page` `u16` 1–4 096, default 256"; "`future_bound` `Duration` 0–3 600 s, default 300 s"; validated whole, the first option out of range named with its value and bound (002 FR-001)
- [X] T030 [C-US1] The core `collection::Core` in `crates/merkv/src/collection/mod.rs`, with no input or output: writes in two steps — stamp and bytes to sign, then the signature — (002 FR-006); hard removal taking the entry out of memory and storage in one batch, keeping only the copy's clock (002 FR-007); reads, pages and count (002 FR-011); one batch in flight, the changes meanwhile judged against the state it will leave and gathered into the next; a failed batch failing its changes and judging the gathered ones again (research R6; data-model *The life of a change*); the module's errors `OpenError`, `WriteError`, `RemoveError`, `ReadError` (002 FR-015)
- [X] T031 [C-US1] The driver in `crates/merkv/src/runtime/mod.rs` and `crates/merkv/src/runtime/writer.rs`: `Store::open(storage, clock)`, `Store::collection(config)`, the `Collection` handle of contracts/api.md; one task per collection owning its core; the signer on tokio's blocking pool; one thread per storage storing batches one at a time and confirming each; an entry reported, published and readable only after its batch is confirmed (003 FR-002)
- [X] T032 [P] [C-US1] Document `docs/signer.md`, `docs/collection.md` and `docs/runtime.md`

**Checkpoint**: an application keeps its own settings in memory — the MVP

---

## Phase 7: User Story C-US2 - Entries from elsewhere are judged before they are kept (Priority: P1)

**Goal**: `apply`, with the policy and the validator as interfaces, every collection kept apart (002 FR-002, FR-004, FR-008, FR-014)

**Independent Test**: with throwaway keys, an entry the policy allows is kept; one by an author it refuses, one the validator refuses, one of another collection and one not greater than the held are each answered with their verdict, nothing kept (002 SC-002)

### Tests for C-US2

- [X] T033 [P] [C-US2] Apply tests in `crates/merkv/src/collection/mod.rs`: each verdict — `Kept { winner }`, `NotGreater { held }`, `Refused { check, reason }` for each `Check`; a policy and a validator that panic or fail counted as refusals; an entry of another collection never kept, read or published

### Implementation for C-US2

- [X] T034 [P] [C-US2] The interfaces in `crates/merkv/src/policy.rs`: `trait WriterPolicy { fn allows(&self, author: &[u8; 32], key: &[u8]) -> Result<(), Refusal>; }`, `trait Validator { fn validates(&self, entry: &Entry) -> Result<(), Refusal>; }` given the whole entry, `Refusal { reason: String }`; "a policy or validator that panics, or returns an error, has refused" (002 FR-002, FR-004)
- [X] T035 [C-US2] `Core::apply` in `crates/merkv/src/collection/mod.rs`: the entry checked on its own (001 FR-012), then against the collection's identifier, the policy, the validator and the bounds, then by the order against the entry held; the `Verdict` and its `Check` of data-model *Verdict* (002 FR-008, FR-014); `Collection::apply` in `crates/merkv/src/runtime/mod.rs`

**Checkpoint**: C-US1 and C-US2 verified, each on its own

---

## Phase 8: User Story C-US3 - Each member writes only its own record (Priority: P1)

**Goal**: the shipped writer policies (002 FR-003)

**Independent Test**: with the policy *own key*, an entry whose key begins with its author's 32 bytes is kept, and one whose key begins with another's is refused, naming the policy

### Tests for C-US3

- [X] T036 [P] [C-US3] Policy tests in `crates/merkv/src/policy.rs`: `None` refuses all; `OwnKey` allows only keys beginning with the author's 32 bytes; `Authors` allows each named author on every key or under its prefix; `Function` calls the closure

### Implementation for C-US3

- [X] T037 [C-US3] `Policy { None, OwnKey, Authors(Vec<Grant>), Function(..) }` in `crates/merkv/src/policy.rs`, `None` the policy of a collection given no other; document `docs/policy.md`

**Checkpoint**: the three P1 stories of 002 verified

---

## Phase 9: User Story S-US1 - Settings survive a restart (Priority: P1)

**Goal**: the on-disk storage, one redb file per copy (003 FR-003, FR-006, FR-007, FR-008)

**Independent Test**: on the on-disk storage, write a hundred keys; close and open it again; every entry is read back identical (003 SC-001)

### Tests for S-US1

- [X] T038 [P] [S-US1] End-to-end test in `crates/merkv/tests/collections.rs`: a hundred keys written, the store closed and opened again, every entry identical, the copy's clock restored so a writer with no clock still stamps above; two programs (or two opens) on one file, the second refused (003 FR-006)

### Implementation for S-US1

- [X] T039 [S-US1] `DiskStorage::open(path)` in `crates/merkv/src/storage/disk.rs`, feature `disk`: the tables of contracts/storage-format.md — `merkv.format` (`"version"` → `u32` `1`), `merkv.clocks` (identifier → "12 bytes: the copy's clock, time then counter, big-endian"), `merkv.entries.<id>` (key → canonical encoding), `merkv.proofs.<id>` (`u64` order → "the two entries' encodings, each preceded by its length as a big-endian `u32`"), `<id>` in lowercase hexadecimal; a file of another version refused, naming it; one batch one write transaction with immediate durability, `store` returning only then; a commit or sync that fails is a failed batch; every call into redb under `catch_unwind`, a panic becoming `StorageError::Damaged` with the operation and message; a database that failed or panicked closed and never used again, the next batch opening the file anew; redb's integrity check run when the file opens, a file it cannot repair refused, naming the cause
- [X] T040 [P] [S-US1] Document the on-disk storage in `docs/storage.md`, saying that entries are stored as they are, readable by whoever reads the file, secrecy at rest being the application's or the medium's (003 FR-007); and that a redb file takes about 1 MiB however few entries it holds

**Checkpoint**: settings survive a restart

---

## Phase 10: User Story S-US2 - A crash leaves all or nothing (Priority: P1)

**Goal**: every batch whole or absent after a crash (003 FR-006; FR-002 on failure)

**Independent Test**: a thousand simulated power cuts at random points while batches are stored; after each, the file opens, every confirmed batch is there, and no batch is half there (003 SC-002)

### Tests for S-US2

- [X] T041 [S-US2] A volatile backend beneath redb in `crates/merkv/src/storage/disk.rs` (`#[cfg(test)]`, the only place that names redb's backend interface): every write held in a cache until synced; a cut after a seeded number of operations lets a random part of the cache reach the file — each write whole or cut short, in any order — and nothing more; a sync made to fail drops what it was to write; the randomness from a seeded generator of the test's own (research R10)
- [X] T042 [S-US2] The power-loss suite in `crates/merkv/src/storage/disk.rs` (`#[cfg(test)]`): numbered batches stored through the volatile backend, a thousand cuts, the file opened after each with every confirmed batch present and no batch half there; a failed sync failing its batch with the collection unchanged, and the next batch storing through a fresh database (depends on T041)
- [X] T043 [P] [S-US2] Add the real card's check to `specs/003-storage/checklists/field.md`: on a Raspberry Pi with an SD card, store batches in a loop, pull the power, open the file

**Checkpoint**: crashes leave all or nothing

---

## Phase 11: User Story S-US3 - A damaged store is caught (Priority: P1)

**Goal**: every stored entry checked when its collection opens (003 FR-004)

**Independent Test**: one byte flipped inside a stored entry stops the collection from opening, naming its key and the cause (003 SC-003); 4 096 entries open, every one checked, within the time of 003 SC-004

### Tests for S-US3

- [X] T044 [P] [S-US3] Damage tests in `crates/merkv/tests/collections.rs`: a byte flipped inside a stored entry; an entry of another collection written into the table; each stops the opening, naming the key and the cause; 4 096 entries opened and checked, timed against 003 SC-004

### Implementation for S-US3

- [X] T045 [S-US3] The load path of `Core` in `crates/merkv/src/collection/mod.rs`: every stored entry checked on its own (001 FR-012, the future bound left out) and against the collection's identifier, the opening refused at the first that fails, naming its key and cause; every stored entry then judged by the policy and the validator, those refused taken out by a hard removal and published (003 FR-004)

**Checkpoint**: every P1 story of the three specifications verified

---

## Phase 12: User Story E-US4 - An author that equivocates is caught (Priority: P2)

**Goal**: the proof of equivocation (001 FR-011)

**Independent Test**: two entries of one author for one key with the same stamp and different digests: neither wins on any copy; the proof is kept; later entries of that author for that key with a stamp not greater are refused (001 SC-005)

### Tests for E-US4

- [X] T046 [P] [E-US4] Equivocation tests in `crates/merkv/src/collection/mod.rs`: neither entry kept, whichever arrives first; the proof kept and stored; the bound of 64 proofs, "the oldest leaving first"; a later entry of that author for that key with a stamp not greater refused, one greater kept

### Implementation for E-US4

- [X] T047 [E-US4] `entry::Proof` in `crates/merkv/src/entry.rs` and its handling in `Core` (`crates/merkv/src/collection/mod.rs`): "At most 64 per collection, the oldest leaving first"; "every entry of that author for that key with a stamp not greater than the proof's is refused"; the proofs in every batch (`proofs_add`, `proofs_drop`) and loaded with the collection; the event `Equivocation(Proof)`

**Checkpoint**: E-US4 verified on its own

---

## Phase 13: User Story E-US5 - A write after a hard removal still wins (Priority: P2)

**Goal**: the copy's clock survives removals (001 FR-007; 002 FR-007)

**Independent Test**: keep an entry stamped an hour ahead of a copy with no clock; remove it by a hard removal; write the key; apply the removed entry again: the write wins

### Tests for E-US5

- [X] T048 [E-US5] The scenario in `crates/merkv/src/collection/mod.rs` (`#[cfg(test)]`), on the in-memory storage and again on disk in `crates/merkv/tests/collections.rs`, the copy's clock reloaded across a restart

### Implementation for E-US5

- [X] T049 [E-US5] Make sure the copy's clock moves on every entry kept, stays after a hard removal and after a failed batch, travels in every batch and loads with the collection, in `crates/merkv/src/collection/mod.rs`

**Checkpoint**: every story of 001 verified

---

## Phase 14: User Story C-US4 - The application watches the collection (Priority: P2)

**Goal**: the subscription (002 FR-013)

**Independent Test**: subscribe to a collection of a hundred entries; see the hundred first, then each change as it happens, none twice and none missing; 4 096 entries and a stream of changes the same way (002 SC-003)

### Tests for C-US4

- [X] T050 [P] [C-US4] Subscription tests in `crates/merkv/src/runtime/mod.rs`: `Held` for every entry first, then `Kept { entry, replaced }`, `Removed { key, entry, why }`, `Refused { entry_digest, check, reason }`, `Equivocation(Proof)` in the order the copy made them; a subscriber that falls behind ended with `Ended { why }`; 4 096 entries, then changes, counted

### Implementation for C-US4

- [X] T051 [P] [C-US4] The events in `crates/merkv/src/collection/events.rs`, as data-model *Events* lists them, with `Removal::Asked` and `Removal::Refused { check, reason }`
- [X] T052 [C-US4] `Collection::subscribe` and `Subscription::next` in `crates/merkv/src/runtime/mod.rs`: one bounded channel per subscriber (research R8), the held entries first under the collection's task so nothing slips between them and the changes, the subscriber that falls behind ended

**Checkpoint**: C-US4 verified on its own

---

## Phase 15: User Story C-US5 - A full collection keeps the keys it has (Priority: P2)

**Goal**: the bounds of entries and bytes (002 FR-012)

**Independent Test**: fill a collection to its bound; an entry of a new key is refused, telling the application once for that key; a newer entry of a held key is kept while the bytes after the replacement stay within the bound

### Tests for C-US5

- [X] T053 [P] [C-US5] Bounds tests in `crates/merkv/src/collection/bounds.rs`: `max_entries` and `max_bytes` each reached; a new key refused once, with the key and the bound; a held key replaced when the bytes after fit, refused when they do not

### Implementation for C-US5

- [X] T054 [C-US5] The accounting in `crates/merkv/src/collection/bounds.rs`, used by write and apply in `crates/merkv/src/collection/mod.rs`: "`max_entries` `u32` 1–1 048 576", "`max_bytes` `u64` up to 4 GiB", counted on the canonical encodings held

**Checkpoint**: C-US5 verified on its own

---

## Phase 16: User Story C-US6 - The policy changes, and the collection follows (Priority: P2)

**Goal**: a new judgement on the application's event (002 FR-010)

**Independent Test**: keep entries of two authors; change the policy to refuse one; ask for a new judgement; that author's entries are taken out and published, with the reason; offered again, they are refused

### Tests for C-US6

- [X] T055 [P] [C-US6] The scenario in `crates/merkv/src/collection/mod.rs` (`#[cfg(test)]`), checking the removals reached the storage in one batch

### Implementation for C-US6

- [X] T056 [C-US6] `Core::judge_again` and `Collection::judge_again` (`crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`): the policy and the validator replaced or told they changed, every held entry judged again, each refused taken out by a hard removal and published as `Removed { why: Removal::Refused { .. } }`; `JudgeError`

**Checkpoint**: C-US6 verified on its own

---

## Phase 17: User Story S-US4 - An application brings its own storage (Priority: P2)

**Goal**: the storage interface proven by one suite of behaviour (003 FR-001; 003 SC-005)

**Independent Test**: a storage over a map, written in the test, passes the same suite as the in-memory and on-disk storages

### Tests for S-US4

- [X] T057 [S-US4] One behaviour suite in `crates/merkv/tests/storages.rs`, run over `MemoryStorage`, `DiskStorage` and a map-backed storage written in the test: load of a new collection; batches keeping, dropping, adding and removing proofs, writing the clock; a failing `store` leaving the collection as before

### Implementation for S-US4

- [X] T058 [S-US4] Whatever the suite finds missing in `crates/merkv/src/storage/mod.rs`; document writing a storage in `docs/storage.md`

**Checkpoint**: every P2 story verified

---

## Phase 18: User Story C-US7 - A relay asks before it passes an entry on (Priority: P3)

**Goal**: a judgement that keeps nothing (002 FR-009)

**Independent Test**: judging an entry gives the verdict applying it would give, and leaves the collection identical — entries, clock, proofs, events and storage — in every test (002 SC-005)

### Tests for C-US7

- [X] T059 [P] [C-US7] Judge tests in `crates/merkv/src/collection/mod.rs`: for each verdict of T033, `judge` and `apply` agree, and after `judge` the state, the published events and the storage's batches are unchanged

### Implementation for C-US7

- [X] T060 [C-US7] `Core::judge` and `Collection::judge` (`crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`), sharing `apply`'s checks and changing nothing

**Checkpoint**: every story of the three specifications verified

---

## Phase 19: Without tokio

- [X] T061 [P] Build and test the crate with `--no-default-features`: `collection::Core` public, driven by a test that feeds it calls, entries, the time and the storage's results and carries out its batches, signing and events (contracts/api.md, *Without tokio*); add the build to `tests/native.sh check`

---

## Phase 20: Closing — the specification becomes the truth again

**Purpose**: no commit leaves the specification and the code disagreeing. This phase is not optional and not the last thing remembered: it is what ends the feature.

- [X] T062 Measure on this Raspberry Pi 4, release profile: 002 SC-001 (a write and a read under 1 ms, in memory), 002 SC-004 (4 096 entries from elsewhere under 2 s, on disk), 001 SC-004 (a check under 1 ms), 003 SC-004 (4 096 entries opened); record the figures in `docs/collection.md` and `docs/storage.md`
- [X] T063 Update the state of every requirement of `specs/001-entries/spec.md` (FR-001 to FR-013), `specs/002-collections/spec.md` (FR-001 to FR-015) and `specs/003-storage/spec.md` (FR-001 to FR-008) — `[pending]` → `[implemented]`, 003 FR-006 with its real-card item in `checklists/field.md`
- [X] T064 Remove from `specs/deviations.md` the row of every requirement that stopped being `[pending]` — in the same commit that changes its state; the list ends empty
- [X] T065 Fill **Code** and **Test** of every requirement with the real paths
- [X] T066 [P] Correct in `docs/` and `README.md` (*The road to 1.0*) what the feature made false; every module has its document and its line in `docs/organization.md`
- [X] T067 Run `mise run test`, `mise run lint`, `mise run clippy` and `mise run spec-status` (expect 36 implemented or field validation, 0 pending, 0 deviations); prune the build artifacts no longer used
- [X] T068 Run `/speckit-converge` until nothing is left to add
- [X] T069 Move plan.md, research.md, data-model.md, quickstart.md, contracts/ and this tasks.md to `specs/002-collections/features/001-local-collections/` (`git mv`) in the PR that closes the work

---

## Dependencies & Execution Order

### Between phases

- **Setup (Phase 1)**: no dependencies
- **Foundation (Phase 2)**: depends on Setup — BLOCKS every story
- **E-US1, E-US2, E-US3 (Phases 3–5)**: depend on Foundation; independent of each other, though E-US3's future bound uses E-US2's clock
- **C-US1 (Phase 6)**: depends on E-US1 to E-US3 (a collection keeps checked, ordered, stamped entries)
- **C-US2, C-US3 (Phases 7–8)**: depend on C-US1
- **S-US1 to S-US3 (Phases 9–11)**: depend on C-US1 (the core makes the batches); S-US2 and S-US3 on S-US1
- **P2 stories (Phases 12–17)**: depend on every P1 story; independent of each other
- **C-US7 (Phase 18)**: depends on C-US2
- **Without tokio (Phase 19)**: depends on C-US1
- **Closing (Phase 20)**: depends on every story

### Within each story

- Tests are written and FAIL before the implementation
- The type and its wire or disk version before the code that sends or stores it
- The core before the driver that runs it
- The story ends before the next priority starts

### What can run in parallel

- Setup: T004, T005, T007
- Foundation: T008–T012 and T014–T017 (different files); T013 waits for T010–T012
- C-US1: T028, T029 and T032 alongside the tests
- The P2 stories, once every P1 story is done, each on its own files: E-US4 and E-US5 touch `collection/mod.rs` and go one after the other; C-US4 (`events.rs`, `runtime/`), C-US5 (`bounds.rs`) and S-US4 (`tests/storages.rs`) can go alongside them

---

## Implementation Strategy

### MVP first

1. Phases 1–2: Setup and Foundation
2. Phases 3–5: the entry's order, stamp and checks
3. Phase 6: C-US1 — **STOP and VERIFY**: an application keeps its own settings in memory

### Incremental delivery

1. MVP → in memory
2. C-US2, C-US3 → entries from elsewhere, judged
3. S-US1 to S-US3 → on disk, crash-safe, damage caught — every P1 story
4. P2 stories → equivocation, removal, subscription, bounds, new judgement, a storage of one's own
5. C-US7, without tokio, closing → the specifications describe what the code does

---

## Notes

- [P] tasks = different files, no dependency
- The [Story] label ties the task to its user story and its domain, for traceability
- Make sure the test fails before implementing
- One commit per task or per logical group
- `MERKV_STANDARDS_DIR` is not set on this host: every clause stays `(clause not verified)` until the maintainer points it at the standards

---

## Phase 21: Convergence

**Purpose**: what `/speckit-converge` found between the plan's documents and the code, once T001–T067
were done. No requirement is unmet; every finding is a document that says less, or other, than the
code does.

| ID | Gap | Severity | Source | Evidence |
|---|---|---|---|---|
| F1 | unrequested | LOW | contracts/api.md | `Store::close` in `crates/merkv/src/runtime/mod.rs`, which T038's restart needs to close a file for certain |
| F2 | contradicts | MEDIUM | contracts/api.md | `Validator::validates` takes the entry's view, as data-model says, not `&Entry`: a write is validated before it is signed (002 FR-006) |
| F3 | unrequested | MEDIUM | data-model *Verdict*, contracts/api.md | `Verdict::Failed { reason }`: the storage failed the batch that held the entry (003 FR-002), or the collection stopped |
| F4 | unrequested | LOW | contracts/api.md *Errors* | `WriteError::Superseded` (a newer entry of the key kept while the write was signed) and `OpenError::Thread` (the storage's thread did not start) |
| F5 | contradicts | LOW | plan *New dependencies*, research R2, R11, R12 | `zeroize` is no direct dependency: ed25519-dalek's feature `zeroize` wipes the key, and merkv names the crate nowhere |
| F6 | unrequested | LOW | contracts/storage-format.md, research R7 | a new file is made under `<name>.new` and renamed into place: the power-loss suite found a file cut while redb made it unreadable |
| F7 | partial | LOW | data-model *Entry* | the newtypes `CollectionId`, `Key`, `Author`, `Value`, `Digest`, `EntryView` are `[u8; 32]`, `Vec<u8>` and `entry::View` in the code, as contracts/api.md gives them; the version is a `u64` constant |
| F8 | partial | LOW | plan *Source* and *Tests* | the tree lacks `src/testing.rs`, `src/collection/tests.rs`, `src/runtime/tests.rs`, `crates/merkv/tests/storages.rs` and the contracts' fixtures; the crash suite lives in `src/storage/disk.rs` (R10); `tests/spec_format.rs` stays where it is, wired by path (T003) |
| F9 | partial | LOW | T040 | a redb file holding a few entries takes 72 KiB (measured), not about 1 MiB; `docs/storage.md` gives the measured figure |

- [X] T070 [P] Add `Store::close` to `contracts/api.md`: waits until every handle of every collection is gone and its work done, then until the storage is dropped (F1)
- [X] T071 [P] Correct `Validator::validates` in `contracts/api.md` to take `&View<'_>` (F2)
- [X] T072 [P] Add `Verdict::Failed { reason }` to data-model *Verdict* and to `contracts/api.md` (F3)
- [X] T073 [P] Name `WriteError::Superseded` and `OpenError::Thread` in `contracts/api.md` *Errors* (F4)
- [X] T074 [P] Remove `zeroize` from the plan's *New dependencies* and from research R11; say in R2 and R12 that ed25519-dalek's feature does the wiping (F5)
- [X] T075 [P] Add the new file's atomic making to `contracts/storage-format.md` *Opening* and research R7 (F6)
- [X] T076 [P] Say in data-model *Entry* that the code gives the fields as byte arrays and slices, the names above being descriptive (F7)
- [X] T077 [P] Complete the plan's source tree and *Tests* paragraph (F8)
- [X] T078 [P] Record the measured size of a small file in research R7 (F9)

---

## Phase 22: Convergence, second pass

| ID | Gap | Severity | Source | Evidence |
|---|---|---|---|---|
| F10 | partial | LOW | quickstart.md | expects 36 implemented; the count is 35 and 003 FR-006 in field validation; the subscription scenario sits in the `runtime` tests; 003 SC-004 and SC-005 have no row |

- [X] T079 Correct `quickstart.md`: the expected count, the subscription's place, rows for 003 SC-004 and SC-005 (F10)

A third pass found nothing left to add.

