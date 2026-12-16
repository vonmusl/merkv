# Specification: Collections

**Domain**: `002-collections`

## Purpose and Scope

A **collection** is a set of keys a copy keeps for an application, each key holding the winning entry
of its key (`specs/001-entries`). The application names the collection by an identifier and gives it
a **writer policy** — who may write which key —, a **validator** — what a valid value is —, its
bounds, and a **signer** for the writes it makes itself. merkv judges every entry against all of them
before it keeps it, stamps and signs the application's own writes, reads the collection back, and
offers it as a subscription: the whole collection first, then each change as it happens.

A copy holds any number of collections, each on its own: an entry signed for one never counts in
another. This domain is about one copy — what it keeps, how it judges and what it reads. Exchanging
entries with other copies belongs to a later domain, which asks this domain's judgement before it
keeps or passes anything on.

**In scope**: the collection's identifier, its configuration and its validation; the writer policies
merkv offers, and the interface of an application's own; the validator; the signer; writing a
key; the hard removal of an entry; applying an entry that came from elsewhere, and the verdict; judging an entry without
keeping it; judging the held entries again; reading by key and by prefix; the bounds of entries and
bytes; the subscription and its events; the errors. Tombstones — values an application writes and
reads as removed — and expiry are the application's, built on what this domain offers (maintainer,
2026-12-16).

**Out of scope**: the entry, its stamp, its order and the checks it passes on its own
(`specs/001-entries`); where entries are kept, and how they survive a restart (`specs/003-storage`);
exchanging entries between copies, which a later domain specifies.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `LIT-CRDT` | The collection as a map of last-writer-wins registers, one per key |
| `LIT-CRDT-BFT` | Every entry judged before it is kept, by rules every copy applies alike |
| `RFC-8032` | The Ed25519 signatures the signer makes |
| `ETSI-303-645` | Validating the input a constrained device receives |
| `NIST-800-53` | Bounds on what an entry can make a copy do, input validation, error handling |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A device writes and reads its own settings (Priority: P1)

An application opens a collection of settings with a signer for its device's key and a policy that
lets that key write every key. It writes a setting, reads it back, takes it out by a hard
removal, and reads it as absent.

**Why this priority**: keeping and reading a value is what every use of merkv starts with.

**Independent Test**: open a collection on the in-memory storage with a throwaway key; write
`net/mtu` = `1280`; read it back with its author and stamp; take it out by a hard removal; read it as absent.

**Acceptance Scenarios**:

1. **Given** an open collection with a signer the policy allows, **When** the application writes a
   key, **Then** reading the key gives the value, the signer's key as author, and the stamp
2. **Given** a key written, **When** the application takes it out by a hard removal, **Then** reading
   it gives absent, and the storage holds nothing of it
3. **Given** a value the validator refuses, **When** the application writes it, **Then** the write
   fails with the validator's reason, nothing is signed and nothing is kept

---

### User Story 2 - Entries from elsewhere are judged before they are kept (Priority: P1)

The application hands the collection entries that came from other copies. Each is kept only when it
is well formed and signed, its author may write its key, its value is valid, and it is greater than
the entry held; otherwise the application learns why.

**Why this priority**: every copy is a gate; an entry one copy keeps without judging reaches every
other.

**Independent Test**: with throwaway keys, hand in an entry the policy allows, one by an author it
does not, one whose value the validator refuses, and one older than the entry held; see the verdicts
kept, refused (not allowed), refused (invalid value) and not greater, and only the first kept.

**Acceptance Scenarios**:

1. **Given** an entry by an author the policy does not allow on that key, **When** it is applied,
   **Then** it is refused, naming the author and the key, and the key is unchanged
2. **Given** an entry not greater than the one held, **When** it is applied, **Then** the verdict is
   *not greater*, with the entry held
3. **Given** a well-formed entry, allowed, valid and greater than the one held, **When** it is
   applied, **Then** it is kept, and every subscriber sees the change

---

### User Story 3 - Each member writes only its own record (Priority: P1)

A network's members share a collection in which each one's record sits under its own key. Under the
policy *own key*, a member writes its record and no one else's.

**Why this priority**: a table in which any member can overwrite another's record is a table any
member can poison.

**Independent Test**: open a collection with the policy *own key*; apply an entry whose key begins
with its author's key, and one whose key begins with another key; see the first kept and the second
refused.

**Acceptance Scenarios**:

1. **Given** the policy *own key*, **When** an author writes a key that begins with its own key,
   **Then** the entry is kept
2. **Given** the policy *own key*, **When** an author writes a key that begins with another key,
   **Then** the entry is refused

---

### User Story 4 - The application watches the collection (Priority: P2)

The application subscribes to a collection to keep a view of it — a table of members, a screen of
settings — and keeps it current without asking again.

**Why this priority**: a view kept by asking again and again spends work when nothing changed and is
late when something did.

**Independent Test**: subscribe to a collection of a hundred entries; see the hundred first, then
each write, hard removal and refusal as it happens, in order, none twice and none missing.

**Acceptance Scenarios**:

1. **Given** a subscription, **When** it starts, **Then** it delivers every entry of the collection,
   then each change as it happens
2. **Given** a subscriber that falls further behind than its bound, **When** the bound is passed,
   **Then** its subscription ends, saying why, and the others go on

---

### User Story 5 - A full collection keeps the keys it has (Priority: P2)

A collection at its bound refuses the entries of new keys, and still takes every newer entry of the
keys it holds.

**Why this priority**: an unbounded collection is a denial of service waiting for an author with many
keys; a bounded one that refused newer entries of the keys it holds would freeze.

**Independent Test**: fill a collection to its bound; apply an entry of a new key and a newer entry
of a held key; see the first refused, with the application told, and the second kept.

**Acceptance Scenarios**:

1. **Given** a collection at its bound of entries, **When** an entry of a new key arrives, **Then** it
   is refused, and the application is told once for that key, with the bound
2. **Given** a collection at its bound, **When** a newer entry of a held key arrives, **Then** it is
   kept

---

### User Story 6 - The policy changes, and the collection follows (Priority: P2)

The owner removes an author from the policy — a revoked member, a device sold. The application says
the policy changed, and every entry that author can no longer write leaves the collection.

**Why this priority**: a policy that judges only what arrives next leaves the revoked author's
entries in place for ever.

**Independent Test**: keep entries of two authors; change the policy to refuse one; ask for the
entries to be judged again; see that author's entries dropped and published as dropped, and the
other's kept.

**Acceptance Scenarios**:

1. **Given** held entries an author wrote, **When** the policy stops allowing that author and the
   application asks for a new judgement, **Then** those entries are taken out by a hard removal, and
   every subscriber sees each, with the reason
2. **Given** those entries taken out, **When** one arrives again from a copy that still holds it,
   **Then** it is refused

---

### User Story 7 - A relay asks before it passes an entry on (Priority: P3)

What carries entries between copies asks the collection whether it would keep an entry before it
passes it on, without keeping it.

**Why this priority**: an entry relayed before it is judged reaches copies that will refuse it,
spending their links and their time.

**Independent Test**: judge an entry without keeping it; see the same verdict that applying it would
give, and the collection unchanged.

**Acceptance Scenarios**:

1. **Given** any entry, **When** the collection judges it without keeping it, **Then** the verdict is
   the one applying it would give, and nothing held, published or stored changes

### Edge Cases

- Writing a key with the value it already holds writes a new entry with a newer stamp.
- An application that removes a key on every copy writes a tombstone — a value it reads as removed —:
  the policy and the validator judge it, and merkv keeps, orders and carries it, like any value.
- A hard removal of a key the copy does not hold changes nothing, and says so.
- A hard-removed entry comes back from any copy that still holds it, unless the policy or the
  validator now refuses it; a write the application made after the removal still wins over it
  (`specs/001-entries`, FR-007).
- A policy or a validator that fails to answer has refused.
- A write the collection's own policy refuses fails before anything is signed.
- Opening a collection whose identifier is already open on the copy fails.
- A collection opened with no signer is read-only: it applies and reads, and refuses to write.
- A read by prefix returns keys in the order of their bytes, one page at a time.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** `[implemented]` — The system MUST open a collection from a configuration the application gives as typed structures — its 32-byte identifier, its writer policy, its validator when it has one, its signer when it writes, its bounds and its future bound (`specs/001-entries`, FR-009) —, validated whole before anything opens, naming the option, the value and the bound of the first one that does not validate; and refuse to open a collection whose identifier is already open on the copy.
  - **Standard**: [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`
- **FR-002** `[implemented]` — The system MUST take as writer policy any implementation of an interface it declares, which, given an author's key and a key, allows the write or refuses it with a reason; and treat a policy that fails to answer as a refusal.
  - **Standard**: [LIT-CRDT-BFT] (clause not verified)
  - **Code**: `crates/merkv/src/policy.rs`
  - **Test**: `crates/merkv/src/policy.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-003** `[implemented]` — The system MUST offer these writer policies: *none*, which refuses every write and is the policy of a collection given no other; *own key*, which allows an author only the keys that begin with its own 32-byte key; *authors*, which allows a set of authors the configuration names, each on every key or on the keys under a prefix the set names; and *function*, which asks a function the application gives.
  - **Standard**: —
  - **Code**: `crates/merkv/src/policy.rs`
  - **Test**: `crates/merkv/src/policy.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-004** `[implemented]` — The system MUST take as validator any implementation of an interface it declares, which, given the whole entry — its key, value, author and stamp —, accepts it or refuses it with a reason; treat a validator that fails to answer as a refusal; and accept every value of a collection given no validator.
  - **Standard**: [ETSI-303-645] §5.13-1 · [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/merkv/src/policy.rs`, `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/src/policy.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-005** `[implemented]` — The system MUST take as signer any implementation of an interface it declares, which gives its Ed25519 public key and signs the bytes it is handed; offer a signer over an Ed25519 key the application hands it; make no key; and hand a signer nothing to sign but an entry's signed bytes under their context (`specs/001-entries`, FR-003).
  - **Standard**: [RFC-8032] §5.1.6 (clause not verified)
  - **Code**: `crates/merkv/src/signer.rs`, `crates/merkv/src/crypto.rs`
  - **Test**: `crates/merkv/src/signer.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-006** `[implemented]` — The system MUST write a key the application gives with a value by checking the bounds, the policy for the signer's key and the validator; then stamping the entry (`specs/001-entries`, FR-007), having the signer sign it, and keeping it; publishing it, and returning it; and signing nothing when a check refuses, the write then failing with the check and its reason.
  - **Standard**: —
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`
- **FR-007** `[implemented]` — The system MUST offer the hard removal of a key the application gives: take its entry out of the copy — out of memory and out of the storage, in one batch (`specs/003-storage`) —, keeping nothing of it but the copy's clock (`specs/001-entries`, FR-007); send nothing to any other copy; publish it; change nothing, and say so, when the key holds nothing; and take the entry again, like any other, when it arrives and the policy and the validator allow it (maintainer, 2026-12-16).
  - **Standard**: [LIT-CRDT] (clause not verified)
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`, `crates/merkv/tests/collections.rs`
- **FR-008** `[implemented]` — The system MUST apply an entry that came from elsewhere by checking it on its own (`specs/001-entries`, FR-012), then against the collection's identifier, the policy, the validator and the bounds, then by the order against the entry held; and give back a verdict — *kept*, with the new winner; *not greater*, with the entry held; or *refused*, with the check that failed and its reason —, publishing every entry kept and every refusal.
  - **Standard**: [LIT-CRDT] · [LIT-CRDT-BFT] (clause not verified)
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`
- **FR-009** `[implemented]` — The system MUST judge an entry without keeping it, giving the verdict FR-008 would give and changing nothing held, published or stored.
  - **Standard**: [LIT-CRDT-BFT] (clause not verified)
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`
- **FR-010** `[implemented]` — The system MUST, when the application says its policy or its validator changed, judge every held entry again by them, take each one they now refuse out by a hard removal (FR-007), and publish each, with the reason.
  - **Standard**: [LIT-CRDT-BFT] (clause not verified)
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`
- **FR-011** `[implemented]` — The system MUST read a key, giving its value, its author and its stamp, or absent when the key holds no entry; read the keys under a prefix in the order of their bytes, one page at a time within the bound of the table *Limits*, each page saying where the next one starts; and give the number of keys held.
  - **Standard**: —
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`
- **FR-012** `[implemented]` — The system MUST hold no more entries and no more bytes of entries than the collection's bounds; refuse an entry of a new key that would pass either bound, telling the application once for that key, with the key and the bound; and keep a newer entry of a held key whenever the bytes after the replacement stay within the bound.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: `crates/merkv/src/collection/bounds.rs`, `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/src/collection/bounds.rs`, `crates/merkv/src/collection/tests.rs`
- **FR-013** `[implemented]` — The system MUST offer a collection as a subscription that delivers every entry held first, then each change as it happens — an entry kept or replaced, an entry taken out by a hard removal with the reason, a refusal, an equivocation found —, in the order the copy made them, none twice and none missing; and end a subscription whose subscriber falls further behind than the bound of the table *Limits*, saying why, without holding back the others.
  - **Standard**: —
  - **Code**: `crates/merkv/src/collection/events.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/runtime/tests.rs`
- **FR-014** `[implemented]` — The system MUST keep each collection apart: refuse an entry whose collection field is not the collection's identifier, and never keep, read or publish an entry of one collection in another.
  - **Standard**: [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/merkv/src/entry.rs`, `crates/merkv/src/collection/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/tests/collections.rs`
- **FR-015** `[implemented]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — open, write, remove, apply, judge, read, subscribe —, the collection and the key where they are known, the cause, and the limit or value involved.
  - **Standard**: [NIST-800-53] SI-11 (clause not verified)
  - **Code**: `crates/merkv/src/collection/mod.rs`, `crates/merkv/src/runtime/mod.rs`
  - **Test**: `crates/merkv/src/collection/tests.rs`, `crates/merkv/src/runtime/tests.rs`

### Limits

| Limit | Value |
|---|---|
| Entries a collection holds | 4 096 by default, configurable from 1 to 1 048 576 |
| Bytes of entries a collection holds | 16 MiB by default, configurable up to 4 GiB |
| Keys in one page of a read by prefix | 256 by default, configurable from 1 to 4 096 |
| Changes waiting for one subscriber | 1 024; a subscriber further behind is ended |

### Key Entities

- **Collection**: the keys a copy keeps under one identifier, each with its winning entry, with the
  policy, the validator, the signer and the bounds the application gave.
- **Writer policy**: who may write which key; the owner's rule, plugged in.
- **Validator**: what a valid value is; the application's rule, plugged in.
- **Signer**: the application's key, behind an interface, that signs the application's own writes.
- **Hard removal**: an entry taken out of one copy, nothing of it kept but the copy's clock; not
  carried to any other copy.
- **Tombstone**: a value an application writes and reads as removed; merkv's to carry, the
  application's to mean.
- **Verdict**: what applying or judging an entry gives: kept, not greater, or refused with its reason.
- **Subscription**: the whole collection, then each change as it happens.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A write and a read of a key take under one millisecond on a small board, on the
  in-memory storage.
- **SC-002**: Every entry the tests make disallowed, invalid, foreign or over a bound is refused, with
  its reason, in 100% of the tests.
- **SC-003**: A subscription to a collection of 4 096 entries delivers all of them and then every
  change, none twice and none missing, in 100% of the tests.
- **SC-004**: Applying 4 096 entries that came from elsewhere takes under two seconds on a small board.
- **SC-005**: Judging an entry without keeping it leaves the collection identical, in 100% of the
  tests.

## Assumptions

- The application authenticates where entries come from; merkv judges their authors, not whoever
  carried them.
- A writer policy and a validator answer alike on every copy for the same entry; one that answers
  differently on different copies makes those copies hold different entries, and that is the
  application's to avoid.
- Values are the application's bytes; merkv does not read them, beyond handing them to the validator.
- The signer's key is the application's, made and kept where the application chooses.

## Related Documentation

- [`docs/organization.md`](../../docs/organization.md) — the repository's map, and the rules that cross
  modules; each module's own document comes with its code
