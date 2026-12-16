# Storage

**What keeps a collection across restarts: in memory, on disk, or the application's own — each storing a batch whole or not at all.**

---

## 💡 About

📦 A storage loads a collection and stores batches (spec 003, FR-001). A batch is everything one change of the collection asks: the entries to keep, the keys to drop, the proofs of equivocation to add and drop, and the copy's clock. `store` returns only once the batch is durable: after a crash it is there whole or absent, and a batch it confirmed is there. A failed batch is a failed change ([collection.md](collection.md)). merkv calls a storage from one thread, one call at a time ([runtime.md](runtime.md)).

🧠 `MemoryStorage` keeps everything in maps: a copy that needs nothing across restarts, and the tests.

💾 `DiskStorage` keeps every collection of a copy in one redb file, at the path the application gives (FR-006). Each batch is one write transaction committed with immediate durability: redb writes the new pages, syncs them, writes the header that points at them and syncs again, so a cut leaves the old state or the new one. A new file is made under another name, its format written and synced, then renamed into place and its folder synced: a cut while the file is made leaves no file, or one that opens. redb's lock on the file refuses a second program, and its integrity check runs whenever the file opens. The file holds the format version, one table of entries and one of proofs per collection, and one table of the copies' clocks.

📐 A file that holds a few entries takes 72 KiB on disk (measured, redb 5.0.1); it grows with what it holds.

🩹 A damaged file can make an engine panic rather than fail. Every call into redb runs under `catch_unwind`; a panic is reported as damage, and a database that failed or panicked is closed and never used again — the next call opens the file anew.

🔎 Opening a collection checks every entry it loads (FR-004), on its own and against the key it is stored under, and every proof: a byte flipped on the card stops the opening, naming the key and what was wrong, rather than serving the entry. The entries the policy or the validator now refuse are taken out in a first batch.

⚡ The tests cut the power a thousand times at random points while batches are stored (SC-002): a backend beneath redb holds what it writes in a volatile cache until it syncs, as an SD card does, and a cut lets a random part of that cache reach the file — each write whole or cut short, in any order. After every cut the file opens, every confirmed batch is there, and no batch is half there. A real card pulled from its power is checked by hand ([`checklists/field.md`](../specs/003-storage/checklists/field.md)).

🔓 Both storages keep entries as they are — signed, not secret (FR-007): whoever reads the program's memory or the file reads every key and value. Secrecy at rest is the application's, which can encrypt its values, or the medium's, an encrypted disk.

🧩 An application can plug in its own storage — a database it already runs, a flash layout of its own — by implementing `Storage`'s two calls:

- `load` hands back everything the storage keeps of a collection: its entries as key and encoding, in the order of the keys' bytes; its proofs as number and two encodings, in the order of the numbers; and the copy's clock. A collection it never stored loads empty.
- `store` applies a batch — drops, keeps, proofs dropped and added, the clock — all or nothing, and returns only once it is durable. An error means the batch is whole or absent, never half there.

One suite of behaviour holds the in-memory storage, the on-disk storage and a storage written in the tests, over a map, to the same answers (SC-005; `crates/merkv/tests/storages.rs`); a storage of the application's can be run through the same calls.

## 📏 Figures

🥧 On a Raspberry Pi 4 at 2.1 GHz with an SD card, release profile: a collection of 4 096 entries opens from disk, every entry checked, in 1.19 s (spec 003, SC-004: under 2 s).
