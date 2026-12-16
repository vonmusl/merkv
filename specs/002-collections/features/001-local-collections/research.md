# Research: Local Collections

**Feature**: `feature/001-local-collections` · **Plan**: [plan.md](plan.md)

Each decision below answers a question of the plan's questionnaire, with why, and what else was
weighed. Where cygnus has already decided the same question, merkv follows it, for the family shares one
philosophy and one stack ([LIT-CYGNUS]).

---

## R1 — One crate, modules inside, features for what can be turned off

- **Decision**: a Cargo workspace with one crate, `crates/merkv`. Its modules: `entry` (fields, stamp,
  order, merge), `encoding` (the canonical encoding), `crypto` (Ed25519 and BLAKE3, wrapped), `clock`,
  `policy` (writer policies and validators), `signer`, `collection` (the core: no input or output),
  `storage` (the interface, the batch), `storage::memory`, `storage::disk`, and `runtime` (the driver
  on tokio). Features, all on by default: `disk` (the on-disk storage and its engine) and `tokio` (the
  driver). With both off, what is left is the core, the entry and the in-memory storage, driven by the
  application.
- **Why**: cygnus's `cygnus-core` is one crate of modules with features for what an application may turn
  off; a second crate would add a public boundary that nothing yet needs. The constitution asks that
  the storage engine sit behind a feature (Principle XII).
- **Alternatives**: a crate per storage backend — more manifests, versions and boundaries for one
  engine; a core crate apart from the driver — worth it only once a second driver exists.

## R2 — Ed25519: ed25519-dalek 3, verified strictly

- **Decision**: `ed25519-dalek` 3, without default features, with `zeroize` — the version cygnus locks.
  Entries are verified with `verify_strict` (RFC 8032 §5.1.7, refusing non-canonical points and small
  orders). The signer merkv offers holds an `ed25519_dalek::SigningKey` the application hands in, which
  the crate's feature `zeroize` wipes when it is dropped; merkv itself names no `zeroize`. Both are
  named only inside `crypto`.
- **Audit**: Quarkslab, 2019, of the dalek crates (partial for today's version) — as cygnus records it.
- **Alternatives**: aws-lc-rs's Ed25519 — audited and validated, but a C library and its build for a
  single primitive merkv uses in two places; ring — no strict verification.

## R3 — BLAKE3: the blake3 crate, in key-derivation mode

- **Decision**: `blake3` 1.8, without default features but `std`. The digest is
  `blake3::Hasher::new_derive_key("merkv-entry-digest-v1")` over the entry's whole encoding — the mode
  BLAKE3 defines for domain separation. Named only inside `crypto`.
- **Audit**: no public audit of the Rust implementation is known. Principle IX lets it in only by the
  maintainer's decision: the maintainer accepted it (2026-12-16), as Accepted Deviation AD-01 of
  `specs/001-entries`, as cygnus took the same crate (its specification 007, AD-01).
- **Alternatives**: SHA-256 from an audited library — outside the constitution's closed list; BLAKE3
  in our own code — an unaudited implementation is no better for being ours.

## R4 — The encoding: our own code, for the subset an entry uses

- **Decision**: merkv encodes and decodes an entry with its own code in `encoding`, for the one subset
  of RFC 8949 it uses: a definite array of unsigned integers and byte strings. The encoder writes every
  head in its shortest form (§4.2.1). The decoder refuses what the encoder would not have written — a
  longer head, an indefinite length, another major type, a field count not the entry's, a byte after
  the end — so a decoded entry is canonical by construction, with no second encoding to compare.
- **Why**: the subset is a few dozen lines a reviewer reads in full, and no package's decoder refuses
  non-canonical input by itself: with `ciborium` or `minicbor`, merkv would still re-encode and
  compare, and lock more packages for less than it needs (Principle XII, simplicity).
- **Proof**: the vectors of RFC 8949 Appendix A for unsigned integers, byte strings and arrays, and a
  refusal for every non-shortest head.
- **Alternatives**: `ciborium` (serde; accepts non-canonical input); `minicbor` (lighter, the same
  gap).

## R5 — The writer's clock, and the copy's clock

- **Decision**: a `Clock` interface gives the time in microseconds since 1970, or none. The clock merkv
  offers reads the system's, and gives none for a time before 2026-01-01: a board with no clock of its
  own starts near 1970 until it is set, and a time that low is no time. An application whose clock
  knows when it is synchronised plugs in its own. The copy's clock — the greatest stamp written or kept
  in a collection — lives in the core and travels with every batch (`specs/001-entries`, FR-007).
- **Why**: a copy that took 1970 for the time would refuse every entry from a set clock as too far
  ahead (FR-009); a clock that says it has no time only loses the future bound until it has one.
- **Alternatives**: always trusting the system clock — the refusal above; never reading a clock —
  stamps would carry no time an application could build on.

## R6 — A core with no input or output, and a driver on tokio

- **Decision**: `collection::Core` is a state machine. It takes the application's calls, entries from
  elsewhere, the time and the storage's results, and gives back the batches to store, the bytes to
  sign, the events to publish and the replies to give. `runtime` drives it on tokio: one task per
  collection owns its core; the signer is called on tokio's blocking pool; one thread per storage
  stores the batches, one at a time, and confirms each.
- **Group commit**: one batch is in flight per collection. Changes that arrive meanwhile are judged
  against the state it will leave and gathered into the next batch; when it is confirmed, they are
  stored together. A batch that fails fails its changes, and the gathered ones are judged again against
  what is held. This is what keeps 4 096 entries from elsewhere within two seconds on a small board
  (SC-004) while a durable commit on an SD card takes milliseconds.
- **Writes in two steps**: the core stamps a write and gives the bytes to sign, holding the stamp; the
  driver has the signer sign them; the core finishes the entry with the signature and gathers it like
  any other change. The copy's clock moves at the first step, so no later stamp reuses it.
- **Why**: the constitution forbids the core input or output (Principle I) and blocking work on the
  executor (Principle XIV); cygnus runs on tokio, so merkv's driver does too.
- **Alternatives**: one batch per change — a durable commit each, too slow on an SD card; an async
  storage interface — the backends merkv ships block, and would hide it.

## R7 — The storage interface, and the two storages

- **Decision**: a synchronous `Storage` interface, called only on the storage's own thread: `load`
  gives a collection's entries, proofs and clock; `store` stores one batch atomically and returns only
  once it is durable.
  - **In memory**: a `HashMap` per collection; `store` replaces what the batch names.
  - **On disk**: redb 5.0.1 ([LIT-REDB]), one file for every collection of a copy. Per collection, a
    table of entries (key → canonical encoding) and a table of proofs; one table of the copy's clocks
    and the file's format version. Every batch is one write transaction committed with immediate
    durability; redb's lock on the file refuses a second program. A call into redb runs under
    `std::panic::catch_unwind`, for a damaged file can make it panic rather than fail, and the panic
    becomes the storage's error. An unknown format version is refused, naming it. A new file is made
    under `<name>.new`, its format written and synced, then renamed into place and its folder synced:
    the power-loss suite found that a cut while redb makes a file leaves one it cannot open. A file
    holding a few entries takes 72 KiB (measured, redb 5.0.1).
- **Why**: the batch is the unit of atomicity the specification asks for (`specs/003-storage`, FR-001,
  FR-002); redb is the engine the constitution names; a panic that crosses into the application's
  process breaks "the cause always travels with the error" (Principle XI).
- **Alternatives**: a file per collection — more files, and no atomic batch across collections, which
  0.2 will need; an append-only log of our own — a storage engine to write and prove.

## R8 — Subscriptions

- **Decision**: a subscription is a bounded `tokio::sync::mpsc` channel of 1 024 events per subscriber,
  whose first events are the collection as it is held. A subscriber whose channel is full is ended, with
  the reason, and the core goes on for the others.
- **Why**: one channel per subscriber holds no one back (`specs/002-collections`, FR-013); a
  broadcast channel drops the oldest events silently, which the specification forbids.

## R9 — Errors

- **Decision**: one error type per module, with `thiserror` 2, as cygnus; each variant carries the
  operation, what it was on, the cause as its source, and the limit or value (Principle XI).

## R10 — Tests

- **Convergence** (`specs/001-entries`, SC-001): eight authors, sixteen keys, a thousand random orders
  with repeats, drawn from a seeded generator of the test's own — no property-testing package.
- **Crashes and power loss** (`specs/003-storage`, SC-002): the on-disk storage runs, in its tests,
  over a backend of the test's own beneath redb that keeps every write in a volatile cache until it is
  synced, as an SD card does. A cut at a random operation lets a random part of the cache reach the
  file — each write whole or cut short, in any order — and nothing more; a sync can also be made to
  fail, dropping what it was to write. A thousand cuts, seeded so a failing case runs again: after
  each, the file opens with every confirmed batch and no batch half there. A killed process is the
  weaker case of the same — its writes stay in the operating system's cache —, so the simulation
  replaces it.
- **A failed sync is a failed write**: the batch fails, the collection stays as it was, and the
  database that failed or panicked is closed and never used again; the next batch opens the file anew.
- **A real SD card** is still checked by hand, power pulled while batches are stored:
  `checklists/field.md` of `specs/003-storage`.

## R11 — The contracts the code brings

- **Decision**: cygnus's `cargo-deps.sh` and `wrapped-libraries.sh`, adapted: the closed list of direct
  dependencies — `ed25519-dalek`, `blake3`, `redb`, `tokio`, `thiserror` — and a ceiling on locked
  packages, measured after the first build: 38; and each wrapped crate named only in its module.
  `zeroize`, first listed, left the list: ed25519-dalek's feature wipes the key, and merkv names it
  nowhere.

## R12 — No secret in merkv but the signer's key

- **Decision**: the only secret merkv holds is the key inside the signer it offers, wiped on drop by
  ed25519-dalek's feature `zeroize`.
  Entries are stored readable (`specs/003-storage`, FR-007).
