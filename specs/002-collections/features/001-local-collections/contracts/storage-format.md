# Contract: The On-Disk File, Format Version 1

**Specification**: [`specs/003-storage`](../../../../003-storage/spec.md), FR-001 to FR-006 ·
**Research**: [R7](../research.md)

One redb file holds every collection of a copy, at the path the application gives. A program that
opens it holds redb's lock on it; a second one is refused.

## Tables

| Table | Key | Value |
|---|---|---|
| `merkv.format` | `"version"` | `u32`: `1` |
| `merkv.clocks` | the collection's 32-byte identifier | 12 bytes: the copy's clock, time then counter, big-endian |
| `merkv.entries.<id>` | the key's bytes | the entry's canonical encoding ([entry-encoding.md](entry-encoding.md)) |
| `merkv.proofs.<id>` | `u64`: the order in which the proof was kept | the two entries' encodings, each preceded by its length as a big-endian `u32` |

`<id>` is the collection's identifier in lowercase hexadecimal.

## One batch, one transaction

A batch is one write transaction: it inserts every entry it keeps, removes every key it drops, adds
and removes its proofs, and writes the collection's clock; it commits with immediate durability, and
`store` returns only then. A failed commit changes nothing.

## Opening

A path where no file is gets a new one, made whole or not at all: under `<name>.new`, its
`merkv.format` written with immediate durability, then renamed to the path and the folder synced — a
power cut leaves no file at the path, or one that opens. A file with no `merkv.format` table is new,
and gets version 1. Any other version is refused, naming
it. Loading a collection reads its two tables and its clock; every entry is then checked as 003 FR-004
says, by the core.

## Damage

Every call into redb runs under `catch_unwind`. A panic becomes `StorageError::Damaged`, with the
operation and the panic's message; the collection does not open, or the batch fails.
