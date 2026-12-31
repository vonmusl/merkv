# merkv

[![Crates.io](https://img.shields.io/crates/v/merkv.svg)](https://crates.io/crates/merkv)
[![Docs.rs](https://docs.rs/merkv/badge.svg)](https://docs.rs/merkv)
[![dependency status](https://deps.rs/repo/github/vonmusl/merkv/status.svg)](https://deps.rs/repo/github/vonmusl/merkv)

**Shared state that lives on your machines — copied among them, signed by whoever wrote it, and brought back together by sending only what changed.**

## 📚 Contents

- [💡 About](#-about)
- [🧠 The philosophy](#-the-philosophy)
- [🎯 Why merkv exists](#-why-merkv-exists)
- [🐾 The name](#-the-name)
- [🧭 How it works](#-how-it-works)
- [🗺️ The road to 1.0](#️-the-road-to-10)
- [🚧 Status](#-status)
- [🛠️ Development](#️-development)
- [⚖️ License](#️-license)

---

## 💡 About

🗃️ merkv is a replicated key-value store for machines that share state with no server in the middle. Every machine keeps its own copy of the collections it takes part in; a write is signed by the key of whoever made it, checked by every copy before it is kept, and spread to the others. When two copies meet, they compare one hash; if it matches, they're done, and if it doesn't, they walk down a hash tree and trade exactly the entries that differ. No leader, no quorum, no cloud database — and it keeps working when a machine is cut off, catching up the moment it reconnects.

🧩 It's a CRDT, a map of last-writer-wins registers, with one order every copy applies alike — so the copies converge whatever order the writes arrive in. A copy that refuses a write doesn't stay quiet: it answers with the reason and the entry it holds instead, and the disagreement is over in at most three messages.

🔌 Where the data is kept and how it travels are yours to choose. merkv ships an in-memory map and [redb](https://github.com/cberner/redb) for storage, and [egregora](https://github.com/vonmusl/egregora), the family's overlay, for carrying messages; plug in your own of either — iroh's gossip, or anything else that carries messages. It is built for a small board on a local network as much as for a server: every bound written down, and no clock required.

🦢 It's a sibling of [cygnus](https://github.com/vonmusl/cygnus), my peer-to-peer VPN, and shares its beliefs. cygnus will keep its table of members in it — and so can anything else that needs a few machines to agree on some state without asking anyone's permission.

---

## 🧠 The philosophy

🧠 merkv is built on the same eight beliefs as cygnus, carried over to data. Every goal, rule, specification and line of code here answers to them; the [constitution](.specify/memory/constitution.md) states them as tenets T1 to T8.

🏠 **T1 · Your data stays on your machines.** The state your machines share should live on them — copied among them — and not be parked on someone else's computer so they can read it back. The cloud in reverse.

🪙 **T2 · No trusted third party.** No broker, no cloud database, no coordinator between two copies of your data. Who wrote a value is proven by a signature from the writer's own key: mathematics, not somebody's word.

⛰️ **T3 · The data belongs to its owner.** Whoever owns a system decides who may write what in it and with whom it's shared, and keeps it on their own ground. That's digital sovereignty, and it isn't negotiable.

🐃 **T4 · Free as in freedom.** Free software, in GNU's sense: run it, study it, change it, share it, build on it — under the Mozilla Public License 2.0, a change to its own files stays free. No account to close, no service to depend on.

🌳 **T5 · No center, no leader.** No primary to fail over, no election, no quorum to wait for. Every copy serves what it holds and accepts what its owner allows, keeps going when it's alone, and catches up when it meets the others again.

🔋 **T6 · Small machines count.** Shared state has to work on a small board with little memory, a slow link that comes and goes and a clock that may never have been set — not only on a server in a rack.

🪶 **T7 · Simple and layered.** A small core with the mechanisms; storage, transport and trust plugged in around it. Simple things stay simple.

🛡️ **T8 · Secure without compromise, and honest.** Every value signed and checked before it is kept, every limit written down, and whatever merkv doesn't protect said out loud. merkv signs; it does not hide — secrecy on the wire is the overlay's, and secrecy at rest is yours. I'd rather tell you than pretend.

---

## 🎯 Why merkv exists

🎯 Each goal names the beliefs that call for it; the constitution states them as goals G1 to G7.

| Goal | What it means | Because of |
|---|---|---|
| **G1 · Every copy the same, in the end** | Copies that have seen the same writes hold the same values, chosen by one order, with nobody to ask | T2, T5 |
| **G2 · Only what changed travels** | Two copies in step exchange one hash; two that differ exchange only the difference | T6, T7 |
| **G3 · Writes their owner allows** | Every value signed by its author; who may write what is the owner's policy; a refusal comes with its reasons | T2, T3, T8 |
| **G4 · Any storage, any overlay** | In memory or on disk, over egregora or anything else that carries messages | T4, T6, T7 |
| **G5 · A foundation, not a product** | Mechanisms in the library, policies plugged in | T4, T7 |
| **G6 · It works cut off** | A copy alone keeps serving and writing, and converges when it reconnects | T1, T5, T6 |
| **G7 · Secure and honest by default** | Signatures always checked, every limit written down | T8 |

---

## 🐾 The name

🔤 **merkv** reads two ways, on purpose. Spelled out, it's **M**esh **E**mbedded **R**eplicated **K**ey-**V**alue — the way [redb](https://github.com/cberner/redb) is a **R**ust **E**mbedded **D**ata**B**ase. Said out loud, it's a Merkle KV: the hash tree that lets two copies find what differs in a handful of hashes is the heart of the thing.

---

## 🧭 How it works

✍️ **Every entry is signed.** An entry is a key, a value, its author's Ed25519 key, a stamp and a signature. The stamp is a hybrid logical clock: the author's time when it has one, and a counter, always above everything the author has seen — so a write made after seeing another always wins over it, and a device that never learned the time still writes after what it saw.

🏆 **One order decides, everywhere.** For each key, the winning entry is the greatest by stamp, then author, then digest. Every copy applies the same order to the same entries, so every copy picks the same winner, with no one to ask.

🪦 **Removals are yours to shape.** An entry is a value and nothing more: merkv gives it no kind, no removal mark and no lifetime. To remove a key on every copy, write a *tombstone* — a value your application reads as removed —, and merkv orders and carries it like any other: it is the pattern merkv encourages. A *hard removal* takes an entry out of one copy and keeps nothing of it; it is not carried, and the entry stays out only while your policy or validator refuses it — after a revocation every copy sees, for one.

🌳 **A hash tree per collection.** Each collection is summarized by a Merkle tree of fixed fan-out and bounded depth. When two copies meet, they swap roots in their first message; equal roots end it there. Otherwise they descend only into the branches that differ — or, where most of a branch differs, swap a Bloom filter to find the entries — and trade just those.

📣 **Writes spread once.** A new entry is announced to the neighbours and sent to whoever lacks it. A root restated on a Trickle timer — often right after a change, rarely when all agree — catches anything that slipped through.

🙅 **Refusals are answered.** Every copy checks an entry's signature, its author's right to that key and its value before keeping it. A copy that refuses answers with why, and with the entry it holds instead; three messages at most, and both sides agree.

🔌 **Pluggable all the way down.** Storage, overlay, signer, write policy and value validation are interfaces. merkv makes no key and opens no connection: it talks only to the peers the overlay hands it, and the overlay only to the peers you name. Nothing unwritten connects.

---

## 🗺️ The road to 1.0

🗺️ Version 1 is merkv whole: everything above, specified, implemented and tested. It arrives in steps, each closed before the next begins.

| Step | What it brings |
|---|---|
| **0.1** | Local collections: signed entries and their one order, collections with their write policies, validators and bounds, the subscription, and the in-memory and on-disk storages |
| **0.2** | Only what changed travels: the hash tree of each collection, two copies brought in step by comparing roots, writes pushed once, the root restated on a Trickle timer — over egregora, or any overlay you plug in |
| **0.3** | Refusals answered: the three-message exchange that settles a disagreement between two copies |
| **1.0** | All of it, with cygnus's table of members running on it |

---

## 🚧 Status

> 🚧 **0.1 is built: local collections.** Signed entries and their one order, collections with their write policies, validators and bounds, the subscription, and the storages in memory and on disk — specified, implemented and tested, a thousand simulated power cuts included. Copies don't talk to each other yet: that is 0.2. One requirement waits for a real SD card pulled from its power ([field checklist](specs/003-storage/checklists/field.md)). Running merkv without the standard library, for microcontrollers, is being assessed as a future feature — not promised.

```rust
use merkv::{Config, KeySigner, MemoryStorage, Policy, Signer, Store, SystemClock};

let store = Store::open(MemoryStorage::new(), SystemClock).await?;
let signer = KeySigner::new(&secret);                 // your 32-byte Ed25519 secret
let mut key = signer.public_key().to_vec();           // "own key": every member writes under its key
key.extend_from_slice(b"/net/mtu");
let mut config = Config::new(collection_id);          // the collection's 32-byte identifier
config.signer = Some(Box::new(signer));
config.policy = Box::new(Policy::OwnKey);
let settings = store.collection(config).await?;
settings.write(&key, b"1280").await?;
assert_eq!(settings.read(&key).await?.map(|entry| entry.value().to_vec()), Some(b"1280".to_vec()));
```

---

## 🛠️ Development

🧪 merkv is developed only through Spec-Driven Development with [Spec Kit](https://github.com/github/spec-kit): every change starts in a specification. [AGENTS.md](AGENTS.md) has the working rules, for people and coding agents alike.

```sh
mise run agent-setup -- <agent>   # Spec Kit's commands for your agent, generated and never tracked
mise run test                     # the contracts, then the native suites in a container with no route out
mise run check                    # compile every target, with every feature and with none
mise run clippy                   # lint the Rust code, warnings as errors
mise run lint                     # ShellCheck over every script
mise run spec-status              # what the specifications still ask for
```

---

## ⚖️ License

📜 merkv is free software, under the [Mozilla Public License 2.0](LICENSE). A change to one of merkv's own files stays under it, so what improves merkv comes back to everyone. A program that uses merkv — open or closed, linked any way, on a server or in firmware — keeps the license its author picks, and only has to tell its users where merkv's source is. Copyright © 2026 vonmusl.

🤝 A contribution to merkv is made under the same license.
