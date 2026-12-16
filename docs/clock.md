# Clock

**The time a copy stamps its writes with, when it has one.**

---

## 💡 About

🕰️ A clock gives the time in microseconds since 1970, or none (spec 001, FR-009). The system clock ships: it gives none before 2026-01-01, since a board without a clock of its own starts near 1970 until the network sets it, and a time that low is no time. An application whose clock knows when it is synchronised plugs in its own.

⚖️ The clock decides two things only: the stamp a write takes ([entry.md](entry.md)), and how far ahead of it an entry from elsewhere may be stamped — the future bound, 300 s by default, at most an hour. A copy with no time stamps from its own copy's clock alone and holds no entry to the future bound. merkv never reads a clock to decide which of two entries wins: the order does that, the same on every copy.
