# Specification: Entries

**Domain**: `001-entries`

## Purpose and Scope

An **entry** is what merkv keeps and replicates: one key of one collection, the value its author wrote
there — or its removal —, the author's key, a **stamp**, and the author's signature over all of it.
Every copy of a collection decides from the entries alone which one wins for each key, by **one total
order** that every copy applies alike: by stamp, then by author key, then by digest. A stamp is a
hybrid logical clock — the writer's time where it has one, and a counter —, so a write made after
seeing another wins over it, with or without a clock. Keeping the greater of two entries is
commutative, associative and idempotent, so copies converge whatever the order in which entries
arrive, and however often.

This domain says what an entry is, how it is encoded, signed and stamped, how two entries compare, and
what makes an entry well formed on its own. Whether an entry may be kept — its author's right to the
key, and its value — is the collection's to judge (`specs/002-collections`).

**In scope**: the fields of an entry and their bounds; its canonical encoding; its signature, and the
context it is signed under; its digest; the stamp, and how a writer chooses it; the order; the merge;
removals; an author's equivocation and its proof; an entry's lifetime; the checks an entry passes on
its own, and their order; the errors.

**Out of scope**: who may write which key, a value's validity, keeping and reading entries, the bound
of a collection and the events it publishes (`specs/002-collections`); where entries are kept
(`specs/003-storage`); exchanging entries between copies, which a later domain specifies.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `RFC-8032` | The Ed25519 signature of an entry, and its strict verification |
| `DJB-ED25519` | The signature scheme every entry is signed with |
| `BLAKE3` | The digest of an entry |
| `RFC-8949` | The deterministic encoding an entry is signed, hashed and carried in |
| `LIT-HLC` | The stamp: the writer's time where it has one, and a counter |
| `LIT-LAMPORT` | A write ordered after every write its writer has seen |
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
3. **Given** a removal greater than the value held, **When** it is applied, **Then** the key reads as
   absent; **and When** a greater value is written afterwards, **Then** the key reads as that value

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
   last one and than every stamp it has seen for the key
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

### User Story 5 - Entries that are not renewed age out (Priority: P2)

A collection holds records that their authors must renew — a VPN's table of members, the presence of
devices on a network. An author that stops renewing its entry, because it left or broke, does not
leave it there for ever.

**Why this priority**: a collection with a bound fills with the records of authors who are gone, and
then refuses the ones who arrive.

**Independent Test**: write an entry with a lifetime; stop renewing it; see every copy drop it once
the lifetime has passed, and the key read as absent.

**Acceptance Scenarios**:

1. **Given** an entry whose lifetime has passed, **When** a copy judges the time, **Then** it drops
   the entry and tells the application
2. **Given** an entry whose lifetime has passed, **When** it arrives, **Then** it is refused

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

- **FR-001** `[pending]` — The system MUST represent an entry by exactly the fields of the table *The entry*, and nothing else; and refuse an entry with a field outside its bound, naming the field, its size and the bound, before checking its signature.
  - **Standard**: [NIST-800-53] SI-10 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-002** `[pending]` — The system MUST encode an entry — for its signature, its digest and every copy it travels to — in the deterministic encoding of RFC 8949, one entry giving one byte string; and refuse bytes that are not the canonical encoding of the entry they decode to.
  - **Standard**: [RFC-8949] §4.2 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-003** `[pending]` — The system MUST sign an entry with its author's Ed25519 key over the context `merkv-entry-v1`, a zero byte, and the encoding of every field but the signature; and verify it strictly — the signature's scalar below the group order, the author key a valid point not of small order —, refusing an entry whose signature does not verify under the author key it carries.
  - **Standard**: [RFC-8032] §5.1.6, §5.1.7 · [DJB-ED25519] (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-004** `[pending]` — The system MUST take as an entry's digest the BLAKE3 hash, in its key-derivation mode under the context `merkv-entry-digest-v1`, of the encoding of the whole entry, its signature included.
  - **Standard**: [BLAKE3] §2.6 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-005** `[pending]` — The system MUST compare two entries of one key by their stamp's time, then their stamp's counter, then their author keys as unsigned byte strings, then their digests as unsigned byte strings, the greater winning; and rank entries by this comparison and by no other.
  - **Standard**: [LIT-HLC] · [LIT-CRDT] (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-006** `[pending]` — The system MUST keep, for each key, the greater of the entry it holds and an entry that passed every check, and ignore an entry not greater than the one held, so that any set of entries applied in any order, any number of times, leaves the same entry for each key.
  - **Standard**: [LIT-CRDT] (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-007** `[pending]` — The system MUST stamp a write of its own author with, as time, the largest of the writer's clock when it is set, the time of the writer's last stamp, and the time of every stamp it holds or has seen for that key; and, as counter, zero when that time is above every such stamp's time, or one above the greatest counter among those with that time — moving the time one microsecond forward, with the counter at zero, when the counter would pass its maximum.
  - **Standard**: [LIT-HLC] · [LIT-LAMPORT] (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-008** `[pending]` — The system MUST stamp and order entries with no clock at all, a writer whose clock is not set taking its time from the stamps it has seen; and never read a clock to decide which of two entries wins.
  - **Standard**: [LIT-HLC] (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-009** `[pending]` — The system MUST, when the copy has a clock, refuse an entry whose stamp's time is further ahead of that clock than the future bound of the table *Limits*, naming the stamp and the bound; and take the same entry, offered again, once the clock has caught up.
  - **Standard**: [LIT-HLC] · [NIST-800-53] SI-10 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-010** `[pending]` — The system MUST represent a removal as an entry with no value, signed, stamped and ordered like any other; and read a key whose winning entry is a removal as absent.
  - **Standard**: [LIT-CRDT] (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-011** `[pending]` — The system MUST treat two entries with the same collection, key, author and stamp and different digests as the proof that the author equivocated: keep neither; keep the proof — the two entries — within the bound of the table *Limits*; refuse thereafter every entry of that author for that key whose stamp is not greater than the equivocated one; take again, by the order, an older entry for the key offered afterwards; and tell the application, naming the author, the key and the stamp.
  - **Standard**: [LIT-CRDT-BFT] (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-012** `[pending]` — The system MUST [NEEDS CLARIFICATION: may an entry carry a lifetime after which every copy drops it — so that a collection of records that must be renewed does not fill with those of authors who are gone —; and if so, how does a copy with no clock judge that a lifetime has passed, and how long does a copy keep a removal?].
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-013** `[pending]` — The system MUST check an entry in this order, refusing it at the first check it fails: its size and fields (FR-001), its encoding (FR-002), its collection, its stamp against the future bound (FR-009), its signature (FR-003), and the proofs of equivocation held (FR-011); so that the cheapest checks come first and no signature is verified for an entry that a bound already refuses.
  - **Standard**: [NIST-800-53] SC-5 · [NIST-800-53] SI-10 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-014** `[pending]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — encode, decode, sign, verify, stamp, compare —, the entry's collection, key and author where they are known, the cause, and the limit or value involved.
  - **Standard**: [NIST-800-53] SI-11 (clause not verified)
  - **Code**: —
  - **Test**: —

### The entry

| Field | Size | What it holds |
|---|---|---|
| Version | 1 byte | `1` |
| Collection | 32 bytes | the identifier of the collection the entry belongs to (`specs/002-collections`) |
| Key | 1 to 256 bytes | the key |
| Author | 32 bytes | the author's Ed25519 public key, which signs the entry |
| Time | 8 bytes | the stamp's time, in microseconds since 1970 in UTC |
| Counter | 4 bytes | the stamp's counter |
| Kind | 1 byte | `0` for a value, `1` for a removal |
| Value | 0 to 65 536 bytes | the value; absent in a removal |
| Signature | 64 bytes | Ed25519, by the author, over `merkv-entry-v1`, a zero byte, and the encoding of every field above |

### Limits

| Limit | Value |
|---|---|
| The encoding of an entry | 66 KiB |
| The future bound | 300 s by default, configurable from 0 to 3 600 s |
| Proofs of equivocation kept per collection | 64, the oldest leaving first |

### Key Entities

- **Entry**: one key's value, or its removal, written by one author, stamped and signed.
- **Stamp**: a time and a counter; the time is the writer's clock where it has one, or the greatest it
  has seen.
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

## Assumptions

- Authors' keys are made and kept by the application; merkv signs through the signer the application
  hands it (`specs/002-collections`), and never holds a key it made.
- A writer whose clock runs further ahead of the others than the future bound stamps entries the
  others refuse until their clocks catch up; a clock within the bound loses nothing.
- A stamp orders writes; it says nothing anyone should trust about when a write happened.
- The bytes of an entry are readable by every copy that holds it and by whoever reads the storage:
  merkv signs, and does not hide.

## Related Documentation

- [`docs/organization.md`](../../docs/organization.md) — the repository's map, and the rules that cross
  modules; each module's own document comes with its code
