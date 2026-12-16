# Policy

**Who may write which keys, and which values a collection accepts: the two judges the application gives each collection.**

---

## 💡 About

🛂 The policy answers one question: may this author write this key (spec 002, FR-003)? Four ship. *None* allows nobody, the default: a collection the application has said nothing about takes nothing. *Own key* allows an author every key that begins with its own 32-byte key — one record per member, which only that member can write. *Authors* lists the keys allowed, each with a prefix of keys or all of them. A *function* answers however the application decides.

🧪 The validator judges the entry whole — its key, its value, its author, its stamp — before it is kept (FR-004): a value that does not parse, a record out of range. It sees a view of the entry, so a write is judged before anything is signed.

🚨 A judge that panics refuses: a broken judge never lets an entry through. When the application's rules change — a key revoked, a member gone —, it asks the collection to judge again ([collection.md](collection.md)); every entry the judges now refuse is taken out.
