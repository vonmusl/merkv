# Implementation Plan: Local Collections

**Branch**: `feature/001-local-collections` | **Specification**: [spec.md](../../spec.md), with
[`specs/001-entries`](../../../001-entries/spec.md) and [`specs/003-storage`](../../../003-storage/spec.md)

**Input**: every `[pending]` requirement of `specs/001-entries` (FR-001 to FR-013),
`specs/002-collections` (FR-001 to FR-015) and `specs/003-storage` (FR-001 to FR-008) — merkv's step
0.1. This domain is the feature's main one, and holds its documents.

## Summary

merkv's first step keeps collections on one copy: signed entries with one order that every copy
applies alike, collections that judge every entry by the owner's policy and the application's
validator before keeping it, hard removals, a subscription to every change, and two storages — in
memory and on disk. Nothing travels between copies yet: that is step 0.2. The core is a state machine
with no input or output; a driver on tokio runs it, signs on the blocking pool, and stores on a thread
of its own, gathering the changes that arrive while a batch is in flight into the next one. The
encoding is merkv's own code for the one subset of RFC 8949 an entry uses; Ed25519 and BLAKE3 come from
the crates cygnus locks; the disk is redb.

## Questionnaire of design decisions

Planning opens with these questions. Under the maintainer's standing rule of 2026-12-16, each is
answered first from the designs the maintainer pointed to and from cygnus's principles, which come
first; only what those leave open goes to the maintainer, and no code is written before the answers.

| # | Question | Answer | From |
|---|---|---|---|
| 1 | BLAKE3's Rust implementation has no public audit: may it enter? | **Yes** (maintainer, 2026-12-16): Accepted Deviation AD-01 of `specs/001-entries` | R3 |
| 2 | One crate or several? | One crate, `merkv`, of modules, with the `disk` and `tokio` features | R1 |
| 3 | Which Ed25519? | `ed25519-dalek` 3, verified strictly — cygnus's | R2 |
| 4 | Which encoder for RFC 8949? | merkv's own, for the subset an entry uses; strict decoding | R4 |
| 5 | When has a copy a clock? | When the clock it is given says so; the default gives none before 2026-01-01 | R5 |
| 6 | How does a core with no input or output keep entries only once stored, and stay fast on an SD card? | A driver on tokio; one batch in flight per collection; group commit | R6 |
| 7 | How is a collection laid out on disk? | redb, one file per copy, a table of entries and one of proofs per collection, a table of clocks and the format version | R7 |
| 8 | What carries a subscription? | One bounded channel per subscriber; the subscriber that falls behind is ended | R8 |

## Technical Context

**Crates affected**: `merkv` (new, `crates/merkv`), the workspace's first crate.

**New dependencies**: the first, all from crates.io, each behind its reason:

| Crate | For | Reason | Audit |
|---|---|---|---|
| `ed25519-dalek` 3 (`zeroize`) | the signature of every entry; its feature `zeroize` wipes the signer's key | reliability; the version cygnus locks | Quarkslab, 2019 (partial) |
| `blake3` 1.8 (`std`) | the digest of every entry | reliability; the constitution's hash | none known — 001 AD-01 |
| `redb` 5.0.1 | the on-disk storage, feature `disk` | reliability: a transactional engine is not ours to write | none known; holds no secret |
| `tokio` 1.48 (`rt`, `sync`, `macros`), feature `tokio` | the driver and the subscriptions | simplicity; cygnus's runtime | — |
| `thiserror` 2 | the errors of every module | simplicity; cygnus's | — |

**Wire and disk formats**: the entry's canonical encoding, version 1 ([contracts/entry-encoding.md](contracts/entry-encoding.md));
the on-disk file, format version 1 ([contracts/storage-format.md](contracts/storage-format.md)). Nothing
older exists: a file of another version is refused, naming it.

**Cryptography**: Ed25519 (`ed25519-dalek` 3, strict verification) under `merkv-entry-v1` and a zero
byte; BLAKE3 (`blake3` 1.8) in key-derivation mode under `merkv-entry-digest-v1`. Both named only in
`crypto`. BLAKE3's implementation is unaudited, accepted as 001 AD-01.

**Hosts and networks**: nothing on a network in this step. Durability after a power loss is tested on
the bench by a volatile backend beneath redb (R10), and confirmed on a real SD card by hand:
`specs/003-storage/checklists/field.md`.

**Tests**: unit tests in every module, the power-loss suite among them, in `storage/disk.rs` (R10);
`crates/merkv/tests/` for the collection on disk end to end and the one suite of behaviour every
storage passes; the contracts `cargo-deps.sh` and `wrapped-libraries.sh`, new, in `tests/contracts/`
with their fixtures; everything in the build image with no route out.

**Performance goals**: those of the domains — a write and a read under 1 ms on the in-memory storage
(002 SC-001); 4 096 entries from elsewhere applied under 2 s (002 SC-004); an entry's form and
signature checked under 1 ms (001 SC-004) — on a Raspberry Pi 4.

**Constraints**: no input or output in the core; no blocking work on the executor; every bound of the
three specifications' tables; no secret stored.

## Standards Consulted

`MERKV_STANDARDS_DIR` is not set on this machine: no clause below was checked against its text. The
maintainer is asked to point it at the standards before implementation; until then every clause is
cited as not verified.

| ID | Clauses | Text checked | What it decides in this plan |
|---|---|---|---|
| `RFC-8032` | §5.1.6, §5.1.7 | no — clause not verified | Signing, and strict verification |
| `RFC-8949` | §3, §4.2.1, Appendix A | no — clause not verified | The heads, the shortest form, the test vectors |
| `BLAKE3` | key-derivation mode | no — clause not verified | The digest's context |
| `LIT-HLC` | the update rules | no — clause not verified | The copy's clock and the stamp |
| `LIT-CRDT` | the state-based merge | no — clause not verified | Keeping the greater entry |
| `LIT-REDB` | durability, file lock | no — clause not verified | One transaction per batch, immediate durability, one program per file |
| `NIST-800-53` | SC-5, SI-10, SI-11, SC-28 | no — clause not verified | Bounds, input validation, errors, no secrecy at rest |
| `NIST-800-218` | PW.4.1 | no — clause not verified | The closed list of dependencies |

## Philosophy and Goals

This step serves **G1** (every copy the same, in the end), through **T5**: the one order and its merge
are what let copies decide alone and alike; **G3** (writes their owner allows), through **T2** and
**T3**: every entry is signed and judged by the owner's policy before it is kept; **G6** (it works cut
off), through **T1** and **T6**: a copy keeps and serves its collections with no peer at all, on disk
across restarts; and **G4** and **G5**, through **T7**: storage, signer, policy and validator are
interfaces, and tombstones and expiry are left to the application above. Without this step, there is
nothing for step 0.2 to replicate.

## Constitution Check

*Before Phase 0, and again after Phase 1: both pass.*

| Principle or rule | Verdict |
|---|---|
| I Replication only; rule 3, rule 6 | pass — merkv makes no key and opens no connection; the core does no input or output, the driver and the storages do |
| II Fail closed | pass — every check refuses at the first failure; a policy or validator with no answer refuses; a stored entry that does not check stops the collection from opening |
| III One order | pass — the order is one tuple; the copy's clock survives removals; an entry is a value |
| IV Authorship proven; rule 4 | pass — nothing is kept before its signature, its author's right and its value are checked |
| V Only what changed travels | not touched — step 0.2 |
| VI Refusals are answered | partly — every refusal is a verdict with its reason; the exchange between copies is step 0.3 |
| VII Bounded; rule 5 | pass — every table of limits is enforced, and every page and channel is bounded |
| VIII Sovereign; rule 25 | pass — nothing connects |
| IX Audited cryptography; rules 1, 2 | pass — `ed25519-dalek`: Quarkslab 2019; `blake3`: unaudited, accepted by the maintainer as 001 AD-01 |
| X Opaque library, typed protocol | pass — each crate named only in its module, checked by `wrapped-libraries.sh`; the entry has one encoding |
| XI Explicit errors | pass — one error type per module, with operation, subject, cause and limit |
| XII Distrust of packages | pass — six direct dependencies, each with its reason; a lock ceiling, checked by `cargo-deps.sh` |
| XIII Standards complied with; rule 17 | pass, with every clause marked not verified until `MERKV_STANDARDS_DIR` is set |
| XIV Event-driven | pass — every change is published when it happens; no timer exists in this step |
| Rules 7–11 (code shape) | pass by review, at every task |
| Rules 14, 23, 24 (tests and builds) | pass — throwaway keys, the build image, incremental builds, no route out |

## Open Specification Deviations

*GATE: passes — the 36 rows of `specs/deviations.md` are this feature's own requirements, and this
plan closes every one.*

| Specification | Requirement | What the code does today | Does this plan fix it? |
|---|---|---|---|
| `specs/001-entries/spec.md` | FR-001 to FR-013 | merkv has no code yet | yes |
| `specs/002-collections/spec.md` | FR-001 to FR-015 | merkv has no code yet | yes |
| `specs/003-storage/spec.md` | FR-001 to FR-008 | merkv has no code yet | yes |

## Standards Deviations Found

| Standard | What the standard asks | What the design does | Maintainer's decision |
|---|---|---|---|
| `BLAKE3` (Principle IX) | an implementation with a public audit | `blake3` 1.8, no audit known | keep → AD-01 of `specs/001-entries` (maintainer, 2026-12-16) |

## Impact on the Living Specification

| Specification | Requirement | Change |
|---|---|---|
| `specs/001-entries/spec.md` | FR-001 to FR-013 | `[pending]` → `[implemented]`, with their code and tests |
| `specs/001-entries/spec.md` | AD-01 | new, written with this plan: BLAKE3's unaudited implementation |
| `specs/002-collections/spec.md` | FR-001 to FR-015 | `[pending]` → `[implemented]` |
| `specs/003-storage/spec.md` | FR-001 to FR-008 | `[pending]` → `[implemented]`; a real card's power loss also checked by hand in `checklists/field.md` |

## Project Structure

### Documents of this feature

```text
specs/002-collections/
├── spec.md
├── checklists/requirements.md
├── plan.md              # This file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── api.md           # The public interface of the crate
│   ├── entry-encoding.md
│   └── storage-format.md
├── tasks.md             # Phase 2 (/speckit-tasks)
└── features/001-local-collections/   # where the six above move when the work closes
```

### Source code

```text
Cargo.toml                              # the workspace: one member, edition 2024, Rust 1.97
crates/merkv/Cargo.toml
crates/merkv/src/lib.rs                 # the public surface, and nothing else
crates/merkv/src/entry.rs               # 001: fields, stamp, order, merge, equivocation
crates/merkv/src/encoding.rs            # 001: the canonical encoding (own code)
crates/merkv/src/crypto.rs              # 001: Ed25519 and BLAKE3, wrapped
crates/merkv/src/clock.rs               # 001: the clock interface and the system's
crates/merkv/src/signer.rs              # 002: the signer interface and the key signer
crates/merkv/src/policy.rs              # 002: writer policies, validators
crates/merkv/src/collection/mod.rs      # 002: the core
crates/merkv/src/collection/bounds.rs   # 002: the bounds of entries and bytes
crates/merkv/src/collection/events.rs   # 002: the subscription's events
crates/merkv/src/storage/mod.rs         # 003: the interface and the batch
crates/merkv/src/storage/memory.rs      # 003: in memory
crates/merkv/src/storage/disk.rs        # 003: on disk, redb
crates/merkv/src/runtime/mod.rs         # the driver on tokio
crates/merkv/src/runtime/writer.rs      # the storage's thread
crates/merkv/src/collection/tests.rs    # the core, driven by hand
crates/merkv/src/runtime/tests.rs       # the driver on tokio
crates/merkv/src/testing.rs             # the tests' throwaway keys and seeded draws
crates/merkv/tests/collections.rs       # end to end on disk, and the figures
crates/merkv/tests/storages.rs          # one suite for every storage
tests/spec_format.rs                    # stays here, a test of the crate by path, as cygnus wires it
tests/fixtures/cargo-deps/              # new
tests/fixtures/wrapped-libraries/       # new
tests/contracts/cargo-deps.sh           # new
tests/contracts/wrapped-libraries.sh    # new
docs/entry.md · docs/encoding.md · docs/crypto.md · docs/clock.md · docs/signer.md
docs/policy.md · docs/collection.md · docs/storage.md · docs/runtime.md
docs/organization.md                    # every new file gets its line
```

**Structure decision**: one crate, one module per concern of the three specifications, each with its
document (R1). The core (`collection`) imports no other crate's I/O; `runtime` is the only module that
names tokio, `storage::disk` the only one that names redb, `crypto` the only one that names the dalek
crates and blake3.

## Complexity Tracking

No violation to justify.
