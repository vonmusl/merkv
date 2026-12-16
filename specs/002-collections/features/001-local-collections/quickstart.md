# Quickstart: Proving Local Collections

**Plan**: [plan.md](plan.md) · **Contracts**: [api.md](contracts/api.md),
[entry-encoding.md](contracts/entry-encoding.md), [storage-format.md](contracts/storage-format.md)

How to see, once the tasks are done, that step 0.1 does what its three specifications ask. Everything
runs in the build image, with throwaway keys and no route out.

## Prerequisites

- podman, and the build image `image/Containerfile` builds (`mise run test` builds it when missing).
- `MERKV_STANDARDS_DIR` pointing at the standards, to check the clauses the plan cites.

## Run

```sh
mise run test          # every contract, then the native suites
mise run clippy        # warnings as errors
mise run lint          # ShellCheck
mise run spec-status   # expect: 35 implemented, 1 field validation (003 FR-006), 0 pending, 0 deviations
```

## What each scenario proves

| Scenario | Where | Expected | Proves |
|---|---|---|---|
| Eight authors, sixteen keys, a thousand random orders with repeats, applied to fresh copies | `entry` tests | the same winner for every key on every copy | 001 SC-001 |
| A writer with no clock, and one an hour behind, writes after seeing an entry | `entry` tests | the write wins | 001 SC-002 |
| A write after a hard removal; the removed entry applied again | `collection` tests | the write wins | 001 User Story 5 |
| Tampered, oversized, non-canonical, foreign and far-future entries | `entry`, `encoding` tests | each refused, the check named | 001 SC-003 |
| Two entries of one author, one key, one stamp | `entry` tests | neither wins; the proof kept | 001 SC-005 |
| Write `net/mtu` = `1280`, read it, remove it, read it | `collection` tests, in memory | the value with author and stamp; then absent | 002 User Story 1, SC-001 |
| Disallowed, invalid, foreign and over-bound entries | `collection` tests | refused, with the reason | 002 SC-002 |
| A subscription to 4 096 entries, then a stream of changes | `runtime` tests | all first, then every change, none twice, none missing | 002 SC-003 |
| 4 096 entries applied to a collection on disk | `tests/collections.rs` | under 2 s on a Raspberry Pi 4 | 002 SC-004 |
| A judgement without keeping | `collection` tests | the same verdict; the collection byte-for-byte the same | 002 SC-005 |
| A policy changed; `judge_again`; the refused entry offered again | `collection` tests | taken out, published, then refused | 002 User Story 6 |
| A thousand simulated power cuts at random points while batches are stored | `storage::disk` tests | every batch whole or absent, every confirmed one present | 003 SC-002 |
| A stored entry altered on disk, then the collection opened | `tests/collections.rs` | refused to open, the key and cause named | 003 FR-004 |
| Two programs open one file | `tests/collections.rs` | the second refused | 003 FR-006 |
| 4 096 entries opened from disk, every one checked | `tests/collections.rs` | under 2 s on a Raspberry Pi 4 | 003 SC-004 |
| The in-memory, on-disk and a test's own storage through one suite | `tests/storages.rs` | the same answers | 003 SC-005 |

## On a real board

The bench simulates power cuts beneath redb; a real SD card is still checked by hand, as
`specs/003-storage/checklists/field.md` says: store batches in a loop, pull the power, and open the
file.
