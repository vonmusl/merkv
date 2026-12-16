# Specification: Storage

**Domain**: `003-storage`

## Purpose and Scope

A copy keeps its collections' entries in a **storage**: an interface the application may implement,
of which merkv ships two — one in memory, lost when the program ends, and one on disk, which survives
a restart, a crash and a power loss. merkv asks the storage for what a collection holds when it opens,
and hands it, in one atomic **batch**, what each change keeps and drops; the storage does the input
and output, and merkv's core does none. An entry is reported kept only once the storage has it.
Reading entries back checks them again, and a stored entry that does not check is an error, never a
value: merkv fails closed.

merkv signs, and does not hide: entries are stored as they travel, readable by whoever reads the
storage. Keeping them secret at rest is the application's, or the medium's.

**In scope**: the storage interface; the batch, and its atomicity; what is stored, and in what form;
opening a collection, and checking what is stored; the in-memory storage; the on-disk storage — its
file, its durability and its consistency after a crash; failures of the storage; the errors.

**Out of scope**: the entry and its checks (`specs/001-entries`); the collection, its bounds and its
events (`specs/002-collections`); encryption at rest, backups and the file system, which are the
application's and the host's.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `RFC-8949` | The form every entry is stored in: its canonical encoding |
| `NIST-800-53` | Input validation of what is read back, error handling, protection at rest left to the host |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Settings survive a restart (Priority: P1)

A device keeps its settings on the on-disk storage. It restarts, opens the collection again and finds
every entry it kept, and its next write is stamped above everything it wrote before.

**Why this priority**: a store that forgets on restart is a cache.

**Independent Test**: on the on-disk storage, write a hundred keys; close the storage and open it
again; read the hundred back, identical; write one more and see its stamp above every stamp before.

**Acceptance Scenarios**:

1. **Given** entries kept on the on-disk storage, **When** the program restarts and opens the
   collection, **Then** every entry kept is there, identical
2. **Given** a writer with no clock that restarted, **When** it writes, **Then** its stamp is above
   every stamp it made before the restart

---

### User Story 2 - A crash leaves all or nothing (Priority: P1)

The program dies, or the power goes, while a change is being stored. When the collection opens again,
the change is there whole or not at all, and everything confirmed before it is there.

**Why this priority**: half a change on disk is a copy that disagrees with itself.

**Independent Test**: kill the process at random points of a thousand batches; after each, open the
storage; see every batch either whole or absent, and every confirmed batch present.

**Acceptance Scenarios**:

1. **Given** a batch the storage confirmed, **When** the program crashes afterwards, **Then** the
   batch is there on the next open
2. **Given** a batch not yet confirmed, **When** the program crashes, **Then** on the next open the
   batch is there whole or not at all

---

### User Story 3 - A damaged store is caught (Priority: P1)

A byte of a stored entry changes — a failing flash cell, a hand that edited the file. When the
collection opens, merkv refuses to serve it and says which key is damaged.

**Why this priority**: a damaged value read back as if it were good is replicated to every copy as
good.

**Independent Test**: on the on-disk storage, flip one byte inside a stored entry; open the
collection; see the open fail, naming the key and the check that failed, and no entry served.

**Acceptance Scenarios**:

1. **Given** a stored entry that no longer decodes, or whose signature no longer verifies, **When**
   the collection opens, **Then** it does not open, and the error names the key and the cause

---

### User Story 4 - An application brings its own storage (Priority: P2)

An application on a board with no file system keeps entries in pages of flash. It implements the
storage interface, and merkv works on it as on the storages it ships.

**Why this priority**: small machines keep data in places a file system does not reach.

**Independent Test**: implement the interface over a map in a test; run the same suite of behaviour
the shipped storages pass; see it pass.

**Acceptance Scenarios**:

1. **Given** a storage of the application's own that keeps the interface's contract, **When**
   collections are opened, written and read on it, **Then** they behave as on the shipped storages

### Edge Cases

- A storage that fails a batch leaves the collection exactly as before, and the change is reported
  as failed, not kept.
- Two programs opening the same on-disk file at once: the second is refused.
- A file of a format version merkv does not know is refused, naming the version.
- A stored entry the writer policy no longer allows is dropped when the collection opens, as a
  policy change drops it (`specs/002-collections`, FR-010); a stored entry that does not check on its
  own stops the open.
- The future bound is not applied to stored entries: a clock that went backwards does not refuse what
  was already kept.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** `[implemented]` — The system MUST reach storage only through an interface it declares, which loads everything a collection keeps when the collection opens, and stores one batch at a time atomically — the entries to keep, the keys to drop — those a hard removal or a new judgement took out (`specs/002-collections`, FR-007, FR-010) —, the proofs of equivocation and the copy's clock —; and do no input or output of its own outside the storages it ships.
  - **Standard**: —
  - **Code**: `crates/merkv/src/storage/mod.rs`, `crates/merkv/src/runtime/writer.rs`
  - **Test**: `crates/merkv/tests/storages.rs`
- **FR-002** `[implemented]` — The system MUST report an entry kept, publish it and let reads return it only after the storage confirmed the batch that holds it; and, when the storage fails a batch, leave the collection as it was before, report the change as failed with the storage's cause, and publish nothing of it.
  - **Standard**: [NIST-800-53] SI-11 (clause not verified)
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`
- **FR-003** `[implemented]` — The system MUST store an entry as its canonical encoding (`specs/001-entries`, FR-002) and nothing else, the proofs of equivocation as their two entries, and the copy's clock of each collection (`specs/001-entries`, FR-007), so that a writer with no clock stamps above everything the copy wrote or kept before a restart, removed entries included; and keep nothing of an entry a hard removal took out but that clock.
  - **Standard**: [RFC-8949] §4.2 (clause not verified)
  - **Code**: `crates/merkv/src/storage/mod.rs`, `crates/merkv/src/storage/disk.rs`, `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/tests/storages.rs`, `crates/merkv/tests/collections.rs`
- **FR-004** `[implemented]` — The system MUST, when a collection opens, check every stored entry on its own (`specs/001-entries`, FR-012, the future bound left out) and against the collection's identifier; refuse to open the collection when one does not check, naming its key and the cause; and judge every stored entry by the policy and the validator as a policy change does (`specs/002-collections`, FR-010).
  - **Standard**: [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/tests/collections.rs`
- **FR-005** `[implemented]` — The system MUST offer an in-memory storage, which keeps what it is given for as long as the program runs, and nothing after.
  - **Standard**: —
  - **Code**: `crates/merkv/src/storage/memory.rs`
  - **Test**: `crates/merkv/tests/storages.rs`
- **FR-006** `[field validation]` — The system MUST offer an on-disk storage that keeps every collection of a copy in one file, at a path the application gives; that has every batch it confirmed still there after a crash or a power loss; that leaves a batch it had not confirmed whole or absent; that refuses to open a file another program has open; and that refuses a file whose format version it does not know, naming the version.
  - **Standard**: —
  - **Code**: `crates/merkv/src/storage/disk.rs`
  - **Test**: `crates/merkv/src/storage/disk.rs`, `crates/merkv/tests/collections.rs`, `crates/merkv/tests/storages.rs`
- **FR-007** `[implemented]` — The system MUST store entries as they are, readable by whoever reads the storage, and say so in what it documents of each storage; secrecy at rest is the application's or the medium's.
  - **Standard**: [NIST-800-53] SC-28 (clause not verified)
  - **Code**: `crates/merkv/src/storage/memory.rs`, `crates/merkv/src/storage/disk.rs`
  - **Test**: `crates/merkv/tests/storages.rs`
- **FR-008** `[implemented]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — open, load, store, close —, the collection and the key where they are known, and the cause, the storage's own error carried as its source.
  - **Standard**: [NIST-800-53] SI-11 (clause not verified)
  - **Code**: `crates/merkv/src/storage/mod.rs`, `crates/merkv/src/storage/disk.rs`, `crates/merkv/src/runtime/writer.rs`
  - **Test**: `crates/merkv/src/storage/disk.rs`

### Key Entities

- **Storage**: where a copy keeps its collections; an interface, with an in-memory and an on-disk
  implementation shipped.
- **Batch**: everything one change keeps and drops, stored whole or not at all.
- **Copy's clock**: the greatest stamp the copy wrote or kept in a collection, stored with it so
  that stamps keep rising across restarts and hard removals.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After a restart, every entry the on-disk storage confirmed is read back identical, in
  100% of the tests.
- **SC-002**: A thousand crashes at random points leave every batch whole or absent, and every
  confirmed batch present, in 100% of the runs.
- **SC-003**: Every stored entry the tests damage stops the collection's opening, naming its key, in
  100% of the tests.
- **SC-004**: A collection of 4 096 entries opens from the on-disk storage, every entry checked, in
  under two seconds on a small board.
- **SC-005**: The in-memory storage, the on-disk storage and a storage written in the tests pass the
  same suite of behaviour.

## Assumptions

- The medium keeps what the host says it has flushed; a medium that lies about it loses what it lies
  about.
- The on-disk storage's path is on a file system local to the host, used by one program at a time.
- An application that needs its entries secret at rest encrypts the medium, or brings a storage that
  encrypts.

## Related Documentation

- [`docs/organization.md`](../../docs/organization.md) — the repository's map, and the rules that cross
  modules; each module's own document comes with its code
