# Entry

**A value for a key, signed by its author, stamped by a clock that needs no synchronised time, and ranked the same way on every copy.**

---

## 💡 About

📦 An entry is eight fields: the version of its encoding, the collection it belongs to, its key, its author's Ed25519 key, the stamp's time and counter, its value, and the signature (spec 001, FR-001). It has one meaning — a value for its key — and nothing else: no kind, no mark of removal, no lifetime (FR-010). A tombstone is a value the application writes and reads as removed; an expiry is a rule the application applies to the stamp. merkv keeps neither, so that it never has to guess what an application means by them.

🔏 The author signs `merkv-entry-v1`, a zero byte, and the canonical encoding of the first seven fields (FR-003). The context keeps an entry's signature from ever passing for a signature over anything else; the collection inside it keeps an entry from being replayed into another collection. A signature is checked strictly: a non-canonical signature or a key of small order is refused ([crypto.md](crypto.md)).

🧮 The digest of an entry is BLAKE3 over its whole encoding, under a context of its own (FR-004). Two entries are equal when their digests are.

⚖️ Two entries of one key rank by their stamp's time, then its counter, then the author's key, then the digest (FR-006). Every field breaks a tie the one before left, so the order is total: whatever order entries arrive in, and however often, every copy keeps the same winner for every key. A copy keeps an arriving entry only when it ranks above the one held; an identical one changes nothing. That is a last-writer-wins map, a state-based CRDT.

⏱️ A write takes the larger of the writer's clock and the copy's clock — the greatest stamp the copy wrote or kept —, moving the counter on when the time does not move (FR-007, FR-008). A write after seeing an entry therefore stamps above it whatever the writer's clock says: on a board with no clock, or one an hour behind. When the counter would pass its maximum, the stamp moves a microsecond on. The copy's clock is stored with the collection and survives restarts and hard removals ([storage.md](storage.md)), so a write after a removal still beats the entry removed, should it come back.

🛂 An entry from elsewhere is checked on its own before anything else looks at it (FR-012), cheapest first: its size, before a single head is decoded; its fields and its encoding, byte for byte; its collection; its stamp against the future bound — only when the copy knows the time —; its signature. Each refusal names its check and says what was wrong, with the numbers ([encoding.md](encoding.md)).

🪞 An author who signs two entries of one key with one stamp and different values has equivocated: either could win on a copy that saw only one. The two together are a proof (FR-011); a collection that holds one keeps neither entry, and refuses every entry of that author for that key not stamped above the proof. An honest author never does this, since its clock never gives a stamp twice.

## 📏 Figures

🥧 On a Raspberry Pi 4 at 2.1 GHz, release profile: checking the largest entry, 65 950 bytes, form and signature, takes 810 µs (spec 001, SC-004: under 1 ms).
