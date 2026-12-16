# Normative References

**The catalogue of standards, protocol specifications and technical references merkv's specifications cite — one entry per document, with the identifier used in citations, the reference edition, what it governs here, how the text is obtained and the name of the file the text is looked for in.**

---

## 📐 How this catalogue is used

🔖 Every specification in `specs/` cites a standard by the **identifier** in the first column, followed by the clause: `[RFC-8032] §5.1`, `[RFC-6206] §4.2`. An identifier that is not in this file cannot appear in a specification — whoever needs a new reference first adds its row here.

📁 The texts **are not in the repository**: many are under copyright. They are read from the folder named by the environment variable **`MERKV_STANDARDS_DIR`**, and the **File** column gives the exact name expected inside it. Papers and project documents live in its `literature/` subfolder.

⚠️ A clause is cited as verified only when it was checked against the full text. When the file is not in the folder, or the text is paid, the citation carries the mark **`(clause not verified)`** in the specification itself. A paid text is never asked for: it is cited from public material.

🏷️ In the **Access** column: **paid** is sold by the publisher named; **free** is published in full by the publisher itself or by the authors; **draft** is an IETF working document, free and without an RFC number yet.

---

## 🔐 Cryptography — Bernstein's primitives first

🥇 **merkv's preference in cryptography is for Daniel J. Bernstein's primitives and their descendants** — the **Ed25519** signatures, and **BLAKE3**, whose compression function is ChaCha's quarter round. Where there is a choice, they win over a primitive designed by **NIST** or the **NSA**. The public record behind that trust is in this section: a random number generator designed by the NSA and standardized by NIST carried a back door ([LIT-DUAL-EC]), and NIST's elliptic curves grow from seeds that were never explained, while every constant of Curve25519 is justified ([LIT-SAFECURVES]).

📚 **NIST** documents stay in this catalogue for **practice** — controls, secure development —, and never to choose an algorithm.

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `DJB-ED25519` | D. J. Bernstein, N. Duif, T. Lange, P. Schwabe, B.-Y. Yang — *High-speed high-security signatures* | 2011-09-26 | The signature every entry carries, by its author's key | free (authors) | `literature/PAPER-Ed25519-Bernstein-2011.pdf` |
| `RFC-8032` | RFC 8032 — *Edwards-Curve Digital Signature Algorithm (EdDSA)* | 2017 | Ed25519: keys, signing and verification | free (IETF) | `RFC-8032.txt` |
| `BLAKE3` | J. O'Connor, J.-P. Aumasson, S. Neves, Z. Wilcox-O'Hearn — *BLAKE3: one function, fast everywhere* | version 20211102 | The digest of an entry and the hash of every node of a collection's tree, each under a context of its own | free (authors) | `BLAKE3-spec.pdf` |
| `LIT-DUAL-EC` | D. J. Bernstein, T. Lange, R. Niederhagen — *Dual EC: A Standardized Back Door* | 2015-07-31 | The documented reason for preferring Bernstein over NIST and the NSA | free (authors) | `literature/PAPER-Dual-EC-Bernstein-Lange-Niederhagen-2015.pdf` |
| `LIT-SAFECURVES` | D. J. Bernstein, T. Lange — *SafeCurves: choosing safe curves for elliptic-curve cryptography* | site, read on 2026-12-15 | Rigid constants: why Curve25519 and not NIST's curves | free (authors) | `literature/SAFECURVES-index.html` |

---

## 🧱 Encoding

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `RFC-8949` | RFC 8949 — *Concise Binary Object Representation (CBOR)* | 2020 | A candidate encoding of entries and messages; its deterministic encoding (§4.2) as the model of the one byte string a signature covers | free (IETF) | `RFC-8949.txt` |

---

## 🔁 Replication and reconciliation

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `LIT-MERKLE` | R. C. Merkle — *A Digital Signature Based on a Conventional Encryption Function* (CRYPTO '87) | 1987 | The hash tree: one root that summarizes a collection, and the path that proves or locates an entry | paid (Springer) | — |
| `LIT-ANTI-ENTROPY` | A. Demers, D. Greene, C. Hauser, W. Irish, J. Larson, S. Shenker, H. Sturgis, D. Swinehart, D. Terry — *Epidemic Algorithms for Replicated Database Maintenance* (PODC '87) | 1987 | Rumor spreading and anti-entropy: how copies of a database converge with no coordinator | free (authors) | `literature/PAPER-Epidemic-Demers-1987.pdf` |
| `LIT-SCUTTLEBUTT` | R. van Renesse, D. Dumitriu, V. Gough, C. Thomas — *Efficient Reconciliation and Flow Control for Anti-Entropy Protocols* (LADIS '08) | 2008 | Reconciling by sending each side only what it lacks, with the rate and size of each round bounded | free (authors) | `literature/PAPER-Scuttlebutt-vanRenesse-2008.pdf` |
| `LIT-DYNAMO` | G. DeCandia et al. — *Dynamo: Amazon's Highly Available Key-value Store* (SOSP '07) | 2007 | Hash trees per key range to find which entries two replicas disagree on, exchanging little | free (authors) | `literature/PAPER-Dynamo-DeCandia-2007.pdf` |
| `LIT-PLUMTREE` | J. Leitão, J. Pereira, L. Rodrigues — *Epidemic Broadcast Trees* (SRDS '07) | 2007 | Eager push along a tree and lazy announcement elsewhere: a write's body crosses each link once, and what a link already carried goes by its digest | free (authors) | `literature/PAPER-Plumtree-Leitao-2007.pdf` |
| `LIT-HYPARVIEW` | J. Leitão, J. Pereira, L. Rodrigues — *HyParView: a membership protocol for reliable gossip-based broadcast* (DSN '07) | 2007 | The partial views of the default overlay | free (authors) | `literature/PAPER-HyParView-Leitao-2007.pdf` |
| `LIT-CRDT` | M. Shapiro, N. Preguiça, C. Baquero, M. Zawirski — *Conflict-free Replicated Data Types* (SSS 2011) | 2011 | Convergence with no coordination: a merge every copy applies alike, in any order | free (authors) | `literature/PAPER-CRDT-Shapiro-2011.pdf` |
| `LIT-LAMPORT` | L. Lamport — *Time, Clocks, and the Ordering of Events in a Distributed System* (CACM 21:7) | 1978 | Logical clocks: a write stamped above everything its writer has seen comes after it | free (author) | `literature/PAPER-Clocks-Lamport-1978.pdf` |
| `LIT-HLC` | S. Kulkarni, M. Demirbas, D. Madappa, B. Avva, M. Leone — *Logical Physical Clocks* (OPODIS 2014) | 2014 | The hybrid logical clock that stamps every entry: close to physical time where there is one, causal always, and usable by a device with no clock | free (authors) | `literature/PAPER-HLC-Kulkarni-2014.pdf` |
| `LIT-CRDT-BFT` | M. Kleppmann — *Making CRDTs Byzantine Fault Tolerant* (PaPoC '22) | 2022 | What a malicious copy can do to others' entries, and what signed, content-addressed updates prevent | free (author) | `literature/PAPER-BFT-CRDT-Kleppmann-2022.pdf` |
| `LIT-BLOOM` | B. H. Bloom — *Space/Time Trade-offs in Hash Coding with Allowable Errors* (CACM 13:7) | 1970 | The filter that locates the entries two copies disagree on when most of a branch differs; it locates, it never decides | free (ACM) | `literature/PAPER-Bloom-1970.pdf` |
| `RFC-6206` | RFC 6206 — *The Trickle Algorithm* | 2011 | The timer of the root summaries that find silent drift: frequent after a change, rare when copies agree | free (IETF) | `RFC-6206.txt` |

---

## 🧩 Storage and overlay

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `LIT-REDB` | redb — project documentation: an embedded key-value store in pure Rust, ACID, copy-on-write B-trees | 5.0.1, read on 2026-12-15 | The on-disk storage backend merkv ships | free (online: docs.rs/redb, github.com/cberner/redb) | — |
| `LIT-EGREGORA` | egregora — the family's overlay: specification and constitution (github.com/vonmusl/egregora) | master, 2026 | The overlay merkv ships: it links only the members the network layer admitted, and checks each message's author and signature before it relays it | free (online: github.com/vonmusl/egregora) | — |
| `LIT-IROH-GOSSIP` | n0 — *iroh-gossip*: HyParView membership and PlumTree broadcast over iroh connections, per topic | 0.103.0, read on 2026-12-15 | An overlay an application may plug in instead of egregora: what it carries, whom it talks to, and that it relays a message before the application sees it | free (online: docs.rs/iroh-gossip) | — |

---

## 🛡️ Security practice

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `ETSI-303-645` | ETSI EN 303 645 — *Cyber Security for Consumer Internet of Things: Baseline Requirements* | v3.1.3, 2024 | Small devices: stored security parameters, input validation, resilience to outages, software updates | free (ETSI) | `ETSI-EN-303-645-v3.1.3.pdf` |
| `NIST-800-53` | NIST SP 800-53 — *Security and Privacy Controls* | rev. 5 | Control catalogue: SC-5, SI-7, SI-10, SI-11 | free (NIST) | `NIST-SP-800-53r5.pdf` |
| `NIST-800-218` | NIST SP 800-218 — *Secure Software Development Framework (SSDF)* | 1.1, 2022 | Third-party dependencies and the software supply chain | free (NIST) | `NIST-SP-800-218.pdf` |

---

## 🐾 Inspiration

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `LIT-CYGNUS` | cygnus — a peer-to-peer VPN on iroh, inspired by Yggdrasil: its constitution and specifications | site, read on 2026-12-15 | The philosophy merkv shares — free software, no trusted third party, the owner's sovereignty — and the shape of its workflow | free (online: github.com/vonmusl/cygnus) | — |
