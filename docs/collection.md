# Collection

**Entries under one identifier, each judged before it is kept, kept only once the storage confirmed it, and published as it changes.**

---

## 💡 About

🗂️ A collection is opened from a configuration the application writes as a structure (spec 002, FR-001): its 32-byte identifier, its policy and validator ([policy.md](policy.md)), its signer, if it writes ([signer.md](signer.md)), and its bounds. The configuration is checked whole before anything opens; an option out of range is refused, naming the option, its value and its bound. A copy opens a collection once at a time.

⚖️ An entry from elsewhere is judged in one order (FR-008): on its own ([entry.md](entry.md)); against the proofs of equivocation held; by the policy; by the validator; by the order against the entry the key holds — and an author caught equivocating there takes the held entry out with it —; last, by the bounds. The answer is a verdict: kept, not greater than the entry held, refused by a named check with its reason, or failed, when the storage failed the batch that held it.

✍️ A write is judged before anything is signed (FR-006): the key's and the value's bounds, the policy for the signer's key, the validator, the collection's bounds. Only then is it stamped and handed to the signer; the entry the signature makes is checked like any other before it is kept.

📏 A collection holds at most 4 096 entries and 16 MiB of them by default (FR-012). A new key past either bound is refused; a key it holds may always be replaced while the bytes after stay within bound, so a full collection keeps its keys up to date. A refusal by a bound is told once per key, so a flood of them does not flood the subscribers.

🧠 The collection is a state machine that does no input or output: `collection::Core`. It takes calls, entries, the time and the storage's answers, and gives back batches to store, bytes to sign, replies and events. Two states are kept: what the storage confirmed, which reads see, and what the batch in flight and the changes gathered behind it will leave, which judgements see. One batch is in flight at a time; what arrives meanwhile is gathered and stored in the next, so a burst of entries costs few durable commits — group commit. A batch that fails fails its changes, answered with the storage's cause and published nowhere; what was gathered behind it is judged again against what is held. Nothing is answered, published or readable before its batch is confirmed (spec 003, FR-002).

🗑️ A hard removal takes a key's entry out of this copy alone (FR-007), in memory and in the storage, and sends nothing anywhere. The removed entry can come back from another copy; it stays out only while the policy or the validator refuses it. Asking the collection to judge again (FR-010) runs every held entry past the policy and the validator and takes out, in one batch, each they now refuse, published with the reason.

🔎 Judging an entry without keeping it (FR-009) gives the verdict applying it would give and changes nothing: what a relay asks before it passes an entry on.

📖 Reads see what the storage confirmed (FR-011): one key, one page of a prefix in the order of the keys' bytes, 256 keys a page by default, or the count.

📣 A subscription (FR-013) gives every entry held first, then every change in the order the copy made it: an entry kept, with the one it replaced; an entry taken out, and why; an entry refused, by its digest, with the check and the reason; a proof of equivocation. A subscriber that leaves 1 024 events unread is ended, with the reason, rather than holding the collection back.

## 📏 Figures

🥧 On a Raspberry Pi 4 at 2.1 GHz, release profile, through `Store` and `Collection` on tokio:

| What | Measured | Bound |
|---|---|---|
| A write and a read, in memory (spec 002, SC-001) | 585 µs | 1 ms |
| 4 096 entries from elsewhere applied, on disk (SC-004) | 1.34 s | 2 s |
