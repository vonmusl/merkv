# Runtime

**The driver on tokio: one thread for the storage, one task per collection, the signer on the blocking pool.**

---

## 💡 About

🏠 A `Store` is one copy: one storage, owned by a thread of its own, and one clock (spec 002, FR-001). The storage's thread does one job at a time — a collection loaded, a batch stored —, so a slow card never holds up tokio's workers; a storage that panics fails the job it was doing, as damage, and the thread goes on. `Store::close` waits until every collection's handles are gone and their work done, then until the storage is dropped: a file closed and its lock released, ready to be opened again.

🧵 Each collection is a task that owns its core ([collection.md](collection.md)) and carries out what the core asks: batches to the storage's thread, one in flight at a time; bytes to the signer, on tokio's blocking pool, since a hardware signer may block; replies to the callers; events to the subscribers. A `Collection` is a handle to that task, cheap to clone; the collection closes once every handle is gone and what is in flight is done.

📣 Each subscriber has a channel of 1 024 events of its own. The entries held when it subscribes are taken by the task in the same step that adds the subscriber, so no change slips between them and the changes that follow. A subscriber whose channel is full is ended with the reason, not waited for: one slow reader never holds a collection back.

🔌 Without the feature `tokio`, this module is not built: `collection::Core` is the same state machine, and the application drives it on whatever runtime it has.
