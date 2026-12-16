# Specification Deviations

**Every requirement the specification demands and the code does not meet yet — one row each. The list is empty before any new feature starts.**

---

## 📐 How this list is used

🧭 A **specification deviation** is a functional requirement in the `[pending]` state: the specification says the system MUST do it, and the code does not do it yet. It is written in two places that move together — the requirement's state in its domain's `spec.md`, and its row here — and `tests/contracts/spec-format.sh` refuses one without the other.

🚦 **This list MUST be empty before any new feature starts**, and before any specification is extended (constitution, "Specification deviations come first"). A deviation closes in one of two ways: the code comes to meet the requirement, or the maintainer changes the requirement and the code meets the new text on the same branch. **The row leaves in the same commit that changes the requirement's state.**

🔍 Code found breaking an `[implemented]` requirement is a deviation found: the requirement goes back to `[pending]`, gets its row here, and is fixed first. Only the maintainer opens a deviation on purpose.

---

## 📋 Open deviations

| Specification | Requirement | What the specification requires | What the code does today | Why it is open |
|---|---|---|---|---|
| `001-entries` | FR-001 | Exactly the fields of *The entry*, each within its bound, checked before the signature | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-002 | The deterministic encoding of RFC 8949, non-canonical bytes refused | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-003 | Ed25519 under `merkv-entry-v1`, verified strictly | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-004 | The digest: BLAKE3 under `merkv-entry-digest-v1` over the whole entry | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-005 | One order: time, counter, author, digest | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-006 | The merge: the greater entry kept, any order, any number of times | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-007 | Stamps above the writer's last and every stamp seen for the key | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-008 | Stamping and ordering with no clock | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-009 | Entries further ahead than the future bound refused | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-010 | Removals as entries, read as absent | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-011 | Equivocation proven, both entries dropped, the proof kept | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-012 | An entry's lifetime (to clarify) | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-013 | The checks in order, the cheapest first | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `001-entries` | FR-014 | Typed errors of encoding, signing, stamping and comparing | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-001 | A collection opened from a configuration validated whole; one per identifier | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-002 | The writer policy as an interface; no answer is a refusal | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-003 | The policies *none*, *own key*, *authors* and *function* | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-004 | The validator as an interface; removals not validated | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-005 | The signer as an interface, and one over a key the application hands in | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-006 | Writing: checked, stamped, signed, kept, published | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-007 | Removing a key by writing a removal | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-008 | Applying an entry from elsewhere, with its verdict | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-009 | Judging an entry without keeping it | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-010 | Judging held entries again when the policy changes | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-011 | Reading by key, by prefix in pages, and counting | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-012 | Bounds of entries and bytes; renewals always kept | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-013 | The subscription: the whole first, then each change | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-014 | Collections kept apart by identifier | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `002-collections` | FR-015 | Typed errors of opening, writing, applying, reading and subscribing | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `003-storage` | FR-001 | Storage through an interface: load, and atomic batches | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `003-storage` | FR-002 | Kept only once stored; a failed batch changes nothing | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `003-storage` | FR-003 | Entries stored as their canonical encoding, with proofs and the writer's last stamp | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `003-storage` | FR-004 | Stored entries checked when a collection opens | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `003-storage` | FR-005 | The in-memory storage | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `003-storage` | FR-006 | The on-disk storage: one file, durable, all or nothing, one program at a time | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `003-storage` | FR-007 | Entries stored readable; secrecy at rest the application's | merkv has no code yet | New feature 001-local-collections; closes on its branch |
| `003-storage` | FR-008 | Typed errors of opening, loading and storing | merkv has no code yet | New feature 001-local-collections; closes on its branch |
