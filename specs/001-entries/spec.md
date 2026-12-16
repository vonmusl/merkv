# Specification: Entries

**Domain**: `001-entries`

## Purpose and Scope

An **entry** is what merkv keeps and replicates: one key of one collection, the value its author wrote
there, the author's key, a **stamp**, and the author's signature over all of it.
Every copy of a collection decides from the entries alone which one wins for each key, by **one total
order** that every copy applies alike: by stamp, then by author key, then by digest. A stamp is a
hybrid logical clock — the writer's time where it has one, and a counter —, so a write made after
seeing another wins over it, with or without a clock. Keeping the greater of two entries is
commutative, associative and idempotent, so copies converge whatever the order in which entries
arrive, and however often.

An entry is a value and nothing more: it carries no kind, no mark of removal and no lifetime
(maintainer, 2026-12-16). An application removes a key on every copy by writing a **tombstone** — a
value it reads as removed —, which merkv orders and carries like any other, and which merkv
encourages; it takes an entry out of one copy by a **hard removal** (`specs/002-collections`). Expiry,
where an application wants one, is the application's too, built on the stamp each entry carries.

This domain says what an entry is, how it is encoded, signed and stamped, how two entries compare, and
what makes an entry well formed on its own. Whether an entry may be kept — its author's right to the
key, and its value — is the collection's to judge (`specs/002-collections`).

**In scope**: the fields of an entry and their bounds; its canonical encoding; its signature, and the
context it is signed under; its digest; the stamp, the copy's clock, and how a writer chooses a stamp; the order;
the merge; an author's equivocation and its proof; the checks an entry passes on
its own, and their order; the errors.

**Out of scope**: who may write which key, a value's validity, keeping and reading entries, the bound
of a collection and the events it publishes (`specs/002-collections`); where entries are kept
(`specs/003-storage`); hard removal (`specs/002-collections`); tombstones and expiry, which are the
application's; exchanging entries between copies, which a later domain specifies.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `RFC-8032` | The Ed25519 signature of an entry, and its strict verification |
| `DJB-ED25519` | The signature scheme every entry is signed with |
| `BLAKE3` | The digest of an entry |
| `RFC-8949` | The deterministic encoding an entry is signed, hashed and carried in |
| `LIT-HLC` | The stamp: the writer's time where it has one, and a counter |
| `LIT-LAMPORT` | A write ordered after every write its copy has kept |
| `LIT-CRDT` | The merge: the greater entry kept, whatever the order and however often |
| `LIT-CRDT-BFT` | An author's equivocation; every entry checked before it is kept |
| `NIST-800-53` | Bounds on what an entry can make a copy do, input validation, error handling |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Every copy picks the same winner (Priority: P1)

Two copies of a collection receive the same entries for a key, in different orders and different
numbers of times. Each keeps the same winner, without asking the other.

**Why this priority**: copies that decide alone must decide alike, or they never converge; this is
what makes every copy the same in the end.

**Independent Test**: make random entries from eight authors on sixteen keys; apply them to fresh
copies in a thousand random orders, with repeats; every copy ends with the same winner for every key.

**Acceptance Scenarios**:

1. **Given** two entries for a key with different stamps, **When** they are compared, **Then** the one
   with the greater stamp wins; with equal stamps, the greater author key; with equal authors, the
   greater digest
2. **Given** the same entries in any order and any number of times, **When** they are applied, **Then**
   every copy holds the same winner
3. **Given** a tombstone — a value the application reads as removed — greater than the value held,
   **When** it is applied, **Then** it wins like any value; **and When** a greater value is written
   afterwards, **Then** that value wins

---

### User Story 2 - A write after seeing another wins over it, clock or no clock (Priority: P1)

A small device whose clock was never set, or a machine whose clock runs an hour behind, sees another
author's entry for a key and then writes the same key. Its write wins, everywhere.

**Why this priority**: small machines may never have had a clock, and a clock may be wrong; an order
that trusts wall clocks loses exactly the writes people make last.

**Independent Test**: on a copy with no clock, and on one an hour behind, apply an entry stamped by
another author at the current time, then write the same key; see the new entry win over it on every
copy.

**Acceptance Scenarios**:

1. **Given** a writer that has seen a stamp for a key, **When** it writes that key, **Then** its
   stamp is greater than the one seen
2. **Given** a writer with no clock, **When** it writes twice, **Then** each stamp is greater than its
   last one and than every stamp the copy has kept
3. **Given** a copy with a clock, **When** an entry arrives stamped further ahead of that clock than
   the future bound, **Then** it is refused, naming the stamp and the bound

---

### User Story 3 - Only well-formed, signed entries count (Priority: P1)

An entry with one byte changed, an entry of another collection, a key or a value over its bound, and
an entry not in its canonical encoding each arrive at a copy. Each is refused, the refusal says why,
and none is kept.

**Why this priority**: in a system with no coordinator, every copy is a gate; an entry one copy lets
through reaches all the others.

**Independent Test**: craft each case with a throwaway key; see each refused before it is kept, with
the check that failed named.

**Acceptance Scenarios**:

1. **Given** an entry whose signature does not verify under the author key it carries, **When** it
   arrives, **Then** it is refused
2. **Given** an entry whose key, value or encoding exceeds its bound, **When** it arrives, **Then** it
   is refused before its signature is checked, naming the field, its size and the bound
3. **Given** bytes that decode to an entry but are not its canonical encoding, **When** they arrive,
   **Then** they are refused

---

### User Story 4 - An author that equivocates is caught (Priority: P2)

An author signs two different entries for the same key under the same stamp — by a fault or on
purpose. Whichever copy sees both drops both, keeps the proof, and tells the application; neither
entry ever wins, and the author writes above them with a newer stamp.

**Why this priority**: two entries with the same stamp from one author would otherwise be settled by
the larger digest, which the author can choose; settling it that way rewards the equivocation.

**Independent Test**: with a throwaway key, sign two entries for one key with the same stamp and
different values; apply both, in either order, to copies that hold an older entry of another author;
see neither of the two kept, the proof kept, the application told, and a newer write by the same
author kept.

**Acceptance Scenarios**:

1. **Given** two entries with the same collection, key, author and stamp and different digests,
   **When** a copy holds both, **Then** it keeps neither, keeps the proof, and tells the application,
   naming the author, the key and the stamp
2. **Given** a proof held, **When** an entry of that author for that key arrives with a stamp not
   greater than the equivocated one, **Then** it is refused
3. **Given** a proof held, **When** that author writes the key with a greater stamp, **Then** the
   entry is taken by the order like any other

---

### User Story 5 - A write after a hard removal still wins (Priority: P2)

A copy takes an entry out by a hard removal, and later writes the same key. If the removed entry comes
back from another copy, the new write still wins over it: the copy's clock remembers what it kept.

**Why this priority**: a write the application made last must not lose to an entry it had already
seen and removed.

**Independent Test**: keep an entry stamped an hour ahead of a copy with no clock; take it out by a
hard removal; write the key; apply the removed entry again; see the new write win.

**Acceptance Scenarios**:

1. **Given** a copy that kept an entry and then removed it, **When** it writes the same key, **Then**
   the new stamp is greater than the removed entry's
2. **Given** that write held, **When** the removed entry arrives again, **Then** the write wins

### Edge Cases

- An entry identical byte for byte to the one held is the same entry: applying it changes nothing.
- A writer whose counter would pass its maximum moves its time one microsecond forward and starts its
  counter again at zero.
- A writer whose clock jumps backwards keeps stamping above its last stamp.
- Two authors that write one key under the same stamp are ranked by their keys: the order is
  deterministic, not fair, and an application that needs another tie-break writes with a newer stamp.
- A writer with no clock that has seen no stamp starts at time zero; its counter orders its writes.
- Two entries that are the same entry are no proof of equivocation.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** `[implemented]` — The system MUST represent an entry by exactly the fields of the table *The entry*, and nothing else; and refuse an entry with a field outside its bound, naming the field, its size and the bound, before checking its signature.
  - **Standard**: [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`
  - **Test**: `crates/merkv/src/entry.rs`
- **FR-002** `[implemented]` — The system MUST encode an entry — for its signature, its digest and every copy it travels to — in the deterministic encoding of RFC 8949, one entry giving one byte string; and refuse bytes that are not the canonical encoding of the entry they decode to.
  - **Standard**: [RFC-8949] §4.2 (clause not verified)
  - **Code**: `crates/merkv/src/encoding.rs`, `crates/merkv/src/entry.rs`
  - **Test**: `crates/merkv/src/encoding.rs`, `crates/merkv/src/entry.rs`
- **FR-003** `[implemented]` — The system MUST sign an entry with its author's Ed25519 key over the context `merkv-entry-v1`, a zero byte, and the encoding of every field but the signature; and verify it strictly — the signature's scalar below the group order, the author key a valid point not of small order —, refusing an entry whose signature does not verify under the author key it carries.
  - **Standard**: [RFC-8032] §5.1.6, §5.1.7 · [DJB-ED25519] (clause not verified)
  - **Code**: `crates/merkv/src/crypto.rs`, `crates/merkv/src/entry.rs`
  - **Test**: `crates/merkv/src/crypto.rs`, `crates/merkv/src/entry.rs`
- **FR-004** `[implemented]` — The system MUST take as an entry's digest the BLAKE3 hash, in its key-derivation mode under the context `merkv-entry-digest-v1`, of the encoding of the whole entry, its signature included.
  - **Standard**: [BLAKE3] §2.6 (clause not verified)
  - **Code**: `crates/merkv/src/crypto.rs`, `crates/merkv/src/entry.rs`
  - **Test**: `crates/merkv/src/crypto.rs`, `crates/merkv/src/entry.rs`
- **FR-005** `[implemented]` — The system MUST compare two entries of one key by their stamp's time, then their stamp's counter, then their author keys as unsigned byte strings, then their digests as unsigned byte strings, the greater winning; and rank entries by this comparison and by no other.
  - **Standard**: [LIT-HLC] · [LIT-CRDT] (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`
  - **Test**: `crates/merkv/src/entry.rs`
- **FR-006** `[implemented]` — The system MUST keep, for each key, the greater of the entry it holds and an entry that passed every check, and ignore an entry not greater than the one held, so that any set of entries applied in any order, any number of times, leaves the same entry for each key.
  - **Standard**: [LIT-CRDT] (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-007** `[implemented]` — The system MUST keep, for each collection, the copy's clock — the greatest stamp among those it has written and kept, kept on after the entries themselves are gone —; and stamp a write with, as time, the larger of the writer's clock when it is set and the copy's clock's time; and, as counter, zero when that time is above the copy's clock's, or one above the copy's clock's counter — moving the time one microsecond forward, with the counter at zero, when the counter would pass its maximum.
  - **Standard**: [LIT-HLC] · [LIT-LAMPORT] (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/storage/mod.rs`
  - **Test**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/tests.rs`, `crates/merkv/tests/collections.rs`
- **FR-008** `[implemented]` — The system MUST stamp and order entries with no clock at all, a writer whose clock is not set taking its time from the copy's clock; and never read a clock to decide which of two entries wins.
  - **Standard**: [LIT-HLC] (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`, `crates/merkv/src/clock.rs`
  - **Test**: `crates/merkv/src/entry.rs`, `crates/merkv/src/clock.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-009** `[implemented]` — The system MUST, when the copy has a clock, refuse an entry whose stamp's time is further ahead of that clock than the future bound of the table *Limits*, naming the stamp and the bound; and take the same entry, offered again, once the clock has caught up.
  - **Standard**: [LIT-HLC] · [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-010** `[implemented]` — The system MUST give every entry one meaning — a value for its key —, with no kind, no mark of removal and no lifetime; order and carry a tombstone the application writes like any value; and leave tombstones and expiry to the application (maintainer, 2026-12-16).
  - **Standard**: [LIT-CRDT] (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`
  - **Test**: `crates/merkv/src/entry.rs`
- **FR-011** `[implemented]` — The system MUST treat two entries with the same collection, key, author and stamp and different digests as the proof that the author equivocated: keep neither; keep the proof — the two entries — within the bound of the table *Limits*; refuse thereafter every entry of that author for that key whose stamp is not greater than the equivocated one; take again, by the order, an older entry for the key offered afterwards; and tell the application, naming the author, the key and the stamp.
  - **Standard**: [LIT-CRDT-BFT] (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/tests.rs`, `crates/merkv/tests/collections.rs`
- **FR-012** `[implemented]` — The system MUST check an entry in this order, refusing it at the first check it fails: its size and fields (FR-001), its encoding (FR-002), its collection, its stamp against the future bound (FR-009), its signature (FR-003), and the proofs of equivocation held (FR-011); so that the cheapest checks come first and no signature is verified for an entry that a bound already refuses.
  - **Standard**: [NIST-800-53] SC-5 · [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-013** `[implemented]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — encode, decode, sign, verify, stamp, compare —, the entry's collection, key and author where they are known, the cause, and the limit or value involved.
  - **Standard**: [NIST-800-53] SI-11 (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`
  - **Test**: `crates/merkv/src/entry.rs`

### The entry

| Field | Size | What it holds |
|---|---|---|
| Version | 1 byte | `1` |
| Collection | 32 bytes | the identifier of the collection the entry belongs to (`specs/002-collections`) |
| Key | 1 to 256 bytes | the key |
| Author | 32 bytes | the author's Ed25519 public key, which signs the entry |
| Time | 8 bytes | the stamp's time, in microseconds since 1970 in UTC |
| Counter | 4 bytes | the stamp's counter |
| Value | 0 to 65 536 bytes | the value |
| Signature | 64 bytes | Ed25519, by the author, over `merkv-entry-v1`, a zero byte, and the encoding of every field above |

### Limits

| Limit | Value |
|---|---|
| The encoding of an entry | 66 KiB |
| The future bound | 300 s by default, configurable from 0 to 3 600 s |
| Proofs of equivocation kept per collection | 64, the oldest leaving first |

### Key Entities

- **Entry**: one key's value, written by one author, stamped and signed.
- **Stamp**: a time and a counter; the time is the writer's clock where it has one, or the copy's
  clock's.
- **Copy's clock**: the greatest stamp a copy has written or kept in a collection; it outlives the
  entries.
- **Tombstone**: a value an application writes and reads as removed; to merkv, a value like any other.
- **Author**: the Ed25519 key that signs an entry; who may write which key is the collection's policy.
- **Digest**: the hash of a whole entry, the order's last tie-break and the entry's name.
- **Proof of equivocation**: two entries of one author for one key under one stamp, with different
  digests.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Entries from eight authors on sixteen keys, applied to fresh copies in a thousand random
  orders with repeats, leave every copy with the same winner for every key, in 100% of the runs.
- **SC-002**: A writer with no clock, or with a clock an hour behind, that writes a key after seeing
  another author's entry for it, wins over that entry in 100% of the tests.
- **SC-003**: Every tampered, oversized, non-canonical, foreign or far-future entry in the tests is
  refused before it is kept, with the check that failed named, in 100% of the tests.
- **SC-004**: Checking an entry's form and signature takes under one millisecond on a small board.
- **SC-005**: Neither entry of an equivocation wins on any copy, in 100% of the tests.

## Accepted Deviations

### AD-01 — BLAKE3 from an implementation without a public audit

- **Standard**: [BLAKE3] (clause not verified)
- **What the standard asks**: nothing about audits; constitution Principle IX asks for an implementation with a public audit first
- **What the system does**: computes every entry's digest (FR-004) with the reference implementation of BLAKE3, which has no public third-party security audit
- **Concept**: the reference implementation, by the function's designers, is accepted until an audited one exists
- **Reason**: BLAKE3 is the hash of the constitution's closed list, no audited implementation of it is known, and the maintainer accepted this one (2026-12-16), as cygnus did for its own use of it
- **Goal**: one digest per entry that every copy computes alike — the order's last tie-break, and the entry's name
- **How it reaches the goal**: the implementation is the designers' own, in key-derivation mode under `merkv-entry-digest-v1`, tested against the official vectors, and named in one module only
- **Safeguard**: the digest proves nothing about an entry's author: the Ed25519 signature does, and is checked first. A flaw in the hash could at most let two different entries share a digest — which the order would then rank by their stamp and author first, and which the equivocation check of FR-011 sees as two entries; replacing the implementation is a change inside one module

## Assumptions

- Authors' keys are made and kept by the application; merkv signs through the signer the application
  hands it (`specs/002-collections`), and never holds a key it made.
- A writer whose clock runs further ahead of the others than the future bound stamps entries the
  others refuse until their clocks catch up; a clock within the bound loses nothing.
- A stamp orders writes. Its time is the writer's word for when it wrote, bounded by the future bound,
  and an application may build on it — an expiry of its own, for one — knowing that a writer with no
  clock stamps the times it has seen.
- The bytes of an entry are readable by every copy that holds it and by whoever reads the storage:
  merkv signs, and does not hide.

## Related Documentation

- [`docs/organization.md`](../../docs/organization.md) — the repository's map, and the rules that cross
  modules; each module's own document comes with its code
