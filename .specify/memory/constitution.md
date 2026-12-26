# merkv Constitution

merkv is built from the top down, and every layer answers to the one above it. The **philosophy** is
the root: what merkv believes. The **goals** follow from it: what merkv sets out to do. The **core
principles** follow from both: the constraints merkv imposes on itself to reach its goals without
betraying its beliefs. The specifications under `specs/` follow from the principles, and the code from
the specifications. Every goal names the tenets that motivate it, and every principle the tenets and
goals it serves; a principle that serves none has no place here. Every specification, every plan and
every line of code is checked against what is written here; where a document in `docs/`, a code
comment or a local rule says something else, this constitution prevails.

Standards and references are cited by their identifier in [`specs/standards.md`](../../specs/standards.md).

## Philosophy

What merkv believes. The README tells it in prose; these are its tenets. They are cygnus's, carried to
the data a system shares ([LIT-CYGNUS]).

- **T1 — Your data stays on your machines.** The state a system shares lives on the machines that
  use it, copied among them, and never parked on someone else's computer — the cloud in reverse.
- **T2 — No trusted third party.** No broker, cloud database or coordinator stands between two copies
  of the same data, and who wrote a value is proven by mathematics — a signature by the writer's own
  key —, never by someone's word or someone else's database.
- **T3 — The data belongs to its owner.** Digital sovereignty: whoever owns a system decides who may
  write what in it and with whom it is shared, and keeps it on their own ground.
- **T4 — Free as in freedom.** The software is free to run, study, change and share, as GNU defines
  free software, under the Mozilla Public License 2.0, and it stays so: a change to one of its files
  stays under that license, while anyone may build on it, in the open or not, linked statically or
  not, on a server or in firmware; and whoever uses it is free to leave, for there is no account to
  close and no service to
  depend on.
- **T5 — No center, no leader.** No primary, no election, no quorum to wait for: every copy serves
  what it holds and accepts what its owner allows, keeps working when it is cut off, and catches up
  when it meets the others again.
- **T6 — Small machines count.** Shared state must serve a small board on a local network as well as
  a server: bounded memory, bounded traffic, links that come and go, and clocks that may never have
  been set.
- **T7 — Simple and layered.** The core holds the mechanisms; where the data is kept, how it travels
  and whom to believe are plugged in, and simple things stay simple.
- **T8 — Secure without compromise, and honest.** Every value signed and checked before it is kept,
  every bound written down, as little trust as possible placed anywhere, and whatever is not
  protected said out loud, never hidden.

## Goals

What merkv sets out to do, each because of the tenets it names.

- **G1 — Every copy the same, in the end.** Copies that have seen the same writes hold the same
  values, chosen by one order every copy applies alike, with no coordinator to ask. *From T2, T5.*
- **G2 — Only what changed travels.** Two copies that meet compare a summary and exchange only what
  differs; two copies already in step exchange one hash. *From T6, T7.*
- **G3 — Writes their owner allows.** Every value carries its author's signature, who may write what
  is the owner's policy, and a copy that refuses a write answers why, with what it holds instead.
  *From T2, T3, T8.*
- **G4 — Any storage, any overlay.** Where the data is kept and what carries the messages are
  interfaces: in memory or on disk, over egregora or another overlay, on a server or on a small
  board. *From T4, T6, T7.*
- **G5 — A foundation, not a product.** A library of mechanisms with pluggable policies, free
  software, on which anyone builds what they need — a VPN's table of members, the settings a set of
  devices share. *From T4, T7.*
- **G6 — It works cut off.** A copy keeps serving what it holds, and keeps its own writes, while it
  is alone, and converges once it reconnects, with no clock required. *From T1, T5, T6.*
- **G7 — Secure and honest by default.** Signatures always checked, the least trust, every limit
  written down. *From T8.*

## The Map

Each tenet, the goals it motivates, and the principles that carry it into the specifications.

| Tenet | Goals | Principles |
|---|---|---|
| T1 Your data stays on your machines | G6 | I, VIII |
| T2 No trusted third party | G1, G3 | III, IV, VI, VIII |
| T3 The data belongs to its owner | G3 | I, IV, VIII |
| T4 Free as in freedom | G4, G5 | I, X |
| T5 No center, no leader | G1, G6 | III, VI |
| T6 Small machines count | G2, G4, G6 | V, VII |
| T7 Simple and layered | G2, G4, G5 | I, V, X, XII, XIV |
| T8 Secure without compromise, and honest | G3, G7 | II, IV, VI, VII, VIII, IX, XI, XII, XIII |

## Core Principles

### I. Replication Only

merkv **keeps and replicates entries**: it stores them through a storage backend, orders them, checks
them, summarizes each collection in a hash tree, and exchanges them with other copies through an
overlay. It does nothing else.

- **merkv proves no peer and opens no connection.** Who a peer is, and whether it may take part, is
  decided by the overlay and the application: merkv exchanges messages only with the peers the overlay
  hands it, which the application has authenticated and authorized.
- **merkv makes no key.** Entries are signed through a signer the application provides; the key lives
  where the application keeps it — a file, a hardware module — and never inside merkv.
- **The core does no input or output.** It takes messages and storage results in and gives messages
  and storage requests out; the adapters do the work of the outside world. Whether the core can run
  without the standard library is decided by its own assessment, and is not promised here.
- **Mechanisms in the library, policies plugged in.** The storage, the overlay, the signer, who may
  write which key and what a valid value is are interfaces the application implements, or defaults
  merkv ships: an in-memory map and redb ([LIT-REDB]) for storage, and egregora ([LIT-EGREGORA]) for the
  overlay — the only overlay merkv ships; another, iroh's gossip among them, is the application's to
  plug in through the same interface.
- **Configuration is typed.** merkv defines its configuration as structures and receives them filled
  in; it reads no file and no environment of its own.

**Why:** a replication library that also authenticates peers, opens connections and keeps keys grows
three more attack surfaces and forces one answer on every application. Each application knows best
whom to trust, where to keep its keys and how its messages travel.

**From the philosophy** — T1, T3, T4, T7; G4, G5: a library that keeps no key and decides no trust
leaves both with the owner (T3); keeping the mechanisms in the library and the policies with the
application keeps merkv a foundation anyone may build on, change or leave (T4, G5); and a core with no
input or output runs wherever its adapters do, from a server to a small board (T7, G4).

### II. Fail Closed

Facing an ambiguity, the most restrictive default applies. An entry whose signature, author or value
does not check is never kept and never applied. A stored entry that cannot be read is an error, never
a default value. A write the policy cannot judge is refused. A configuration that does not validate is
refused whole, saying what is wrong; it is never completed with a guess.

**Why:** the silent error is the most expensive one. A value invented in one copy becomes, once
replicated, a wrong value in every copy.

**From the philosophy** — T8; G7: security without compromise means an ambiguity never becomes data,
and honesty means an error says so instead of being covered by a guess.

### III. One Order, the Same Everywhere

Every key of a collection has one winning entry, chosen by **one total order that every copy applies
alike**, from the entries alone: a copy never asks another which value wins, and no copy's wall clock
decides.

- **The order is written once and is total.** Entries compare by their stamp, then by their author's
  key, then by their digest — one tuple, compared field by field, so the order is transitive by
  construction and no two copies can rank three entries in a circle.
- **A stamp is a hybrid logical clock** ([LIT-HLC]): the writer's time where it has one, and a
  counter. A copy's clock moves past every stamp it keeps, and keeps that even when the entry is
  gone; each write is stamped above it ([LIT-LAMPORT]), so a write made after seeing another always
  wins over it.
- **No clock is required.** A device whose clock was never set stamps with the times it has seen and
  its counter, and its writes still come after everything it has seen.
- **Hashes find differences, never decide.** A collection's tree says whether two copies differ and
  where; which entry wins is the order's alone ([LIT-CRDT]).
- **An author's equivocation is caught, not settled.** Two entries from one author for one key with
  the same stamp and different contents are detected, counted and answered by the refusal exchange
  (Principle VI), never decided by the larger digest.
- **The order is a CRDT's merge.** Keeping the winner is commutative, associative and idempotent, so
  copies converge whatever the order in which entries arrive, and however often ([LIT-CRDT]).
- **An entry is a value, and nothing more.** merkv gives an entry no kind, no mark of removal and no
  lifetime. A *tombstone* — a value the application writes and reads as removed — is how a key is
  removed on every copy: merkv encourages the pattern, and orders and carries a tombstone like any
  value. A *hard removal* takes an entry out of one copy and keeps nothing of it but the clock; it is
  not carried, and the entry stays out only while the policy or the validator refuses it. Expiry,
  where an application wants one, is the application's as well.

**Why:** copies that decide alone must decide alike, or they never converge; an order that needs a
coordinator or a clock fails exactly when the network does.

**From the philosophy** — T2, T5; G1: no third party and no leader to ask means every copy must reach
the same answer from the same entries (T2, T5), and that is what makes every copy the same in the end
(G1).

### IV. Authorship Proven

Every entry is **signed by its author's Ed25519 key** ([RFC-8032]), under a context of its own, over
one canonical encoding of the entry; and every copy checks the signature, the author's right to write
that key — the owner's policy — and the value — the application's validator — **before it keeps the
entry**.

- **Nothing unchecked is kept.** An entry that fails any check is refused, counted, and answered
  (Principle VI).
- **Checked before passed on, where the overlay allows it.** A copy relays an entry only after
  checking it, wherever the overlay lets merkv decide what is relayed; an overlay that relays before
  merkv sees a message says so in its specification, and its relaying
  never makes an unchecked entry kept anywhere.
- **The policy is the owner's.** Who may write which key is an interface: one writer per key, a set
  of authors, a rule over the key's shape — merkv ships the common ones and accepts any other.

**Why:** in a system with no coordinator, every copy is a gate; a value one copy lets through without
checking reaches all the others ([LIT-CRDT-BFT]).

**From the philosophy** — T2, T3, T8; G3, G7: authorship is proven by a signature, not by trust in
whoever passed the value along (T2); who may write is the owner's to say (T3, G3); and every copy
checks, the strictest default (T8, G7).

### V. Only What Changed Travels

Copies exchange **only what differs**, and spend nothing when nothing does.

- **Every collection has a hash tree** ([LIT-MERKLE]): a fixed fan-out and a bounded depth, every node
  hashed under a context of its own together with its count. A write recomputes its path to the root;
  no summary is additive or an exclusive or, which can be forged.
- **Two copies that meet compare roots first**, carried in their first message; when the roots differ
  they descend only into the branches that differ ([LIT-DYNAMO]); where most of a branch differs, a
  Bloom filter ([LIT-BLOOM]) locates the entries instead, and it only locates, never decides.
- **A write crosses each link once.** It is announced, and its body goes to whoever lacks it
  ([LIT-PLUMTREE], [LIT-SCUTTLEBUTT]).
- **Silent drift is found without flooding.** Each copy restates its root to its neighbours on a
  Trickle timer ([RFC-6206]) — often after a change, rarely when all agree —, the only periodic
  message merkv sends, and paused while a repair runs.
- **Every repair is bounded and ends.** Frames, rounds, depth and concurrent repairs have limits; a
  repair that twice makes no progress is counted as persistent drift and stops until the next event.

**Why:** a small board on a slow link cannot resend its whole state to every neighbour it meets, and a
server with thousands of entries should not either.

**From the philosophy** — T6, T7; G2: bounded traffic for small machines (T6) by the simplest summary
that finds a difference — one hash when there is none (T7, G2).

### VI. Refusals Are Answered

A copy that refuses an entry **answers** whoever sent it, with the refusal, its reason and the
arguments it holds — the entry it keeps instead, signed by its author. The sender checks them by the
same rules and converges.

- **Three messages settle a disagreement.** After at most three messages between two copies — the
  write, its refusal, and the refusal of the refusal — both hold the same arguments and reach the same
  decision; each sends all its arguments in its turn, and never answers what it already answered.
- **Decisions rest on signed content and verifiable arguments**, never on the sender alone and never
  on the receiver's wall clock.
- **The exchange belongs to merkv, not to an overlay.** It works over any overlay that can carry a
  message back to its sender.
- **An author is never told who it is.** A refusal of an author's own entry is never accepted as
  proof against it: the author writes above it, with a newer version.

**Why:** a refusal kept silent leaves two copies disagreeing until a repair happens to find it; an
answer with its arguments ends the disagreement at once, on the link where it began.

**From the philosophy** — T2, T5, T8; G1, G3: with no coordinator to arbitrate, the copies settle a
disagreement between themselves (T2, T5), by arguments each can check (T8), and so converge (G1) on
what the owner allows (G3).

### VII. Bounded, for Small Machines

Every input and every collection has a bound: entries per collection, size of a key, a value and a
message, the rate at which a peer may send, the depth of a tree, the repairs running at once. Each
bound is written down with its default, and the design never assumes a server's memory or a constant
link ([ETSI-303-645], [NIST-800-53] SC-5).

**Why:** a library that runs on small boards meets exhaustion first; an unbounded input is a denial of
service waiting for its sender.

**From the philosophy** — T6, T8; G4, G7: small machines count (T6, G4), and an honest library says
where its limits are (T8, G7).

### VIII. Sovereign by Default

**Nothing unwritten connects.** merkv talks only to the peers its overlay hands it, and the overlay
only to the peers the application names; no default names a third party's server, relay or entry
node, and merkv sends no telemetry.

- **A collection reaches only its own peers.** Each collection is replicated among the peers the
  application names for it, and none of its entries is ever sent outside them.
- **merkv signs; it does not hide.** Every copy reads every entry it holds, and so does whoever reads
  a storage backend's files. Secrecy between copies is the overlay's encryption, and secrecy at rest
  is the application's or the storage's; the specifications say which is which.

**Why:** a store that phones home, or that trusts a stranger's server to find its peers, has handed
its owner's data to someone else.

**From the philosophy** — T1, T2, T3, T8; G6, G7: the data stays among the owner's machines (T1, T3),
with no third party in the path (T2), and what merkv does not protect is said (T8).

### IX. Audited Cryptography, Bernstein First

merkv's own cryptography is **Ed25519** for signatures ([DJB-ED25519]) and **BLAKE3** for digests and
the nodes of every tree ([BLAKE3]), each under a context of its own; Bernstein's primitives and their
descendants win where the choice is free ([LIT-DUAL-EC], [LIT-SAFECURVES]). An implementation with a
public audit is preferred; one without enters only by the maintainer's decision, written as an
Accepted Deviation of the specification that uses it. A signer or verifier the application plugs in is
its own.

**Why:** a signature scheme is only as strong as its weakest implementation, and an unaudited one is a
risk the maintainer decides, never a contributor.

**From the philosophy** — T8; G7: the strongest means, by default, and their weak points written
down.

### X. An Opaque Library, a Typed Protocol

- **Every third-party crate whose use is complex** — the storage engine, the overlay, the signature
  and hash implementations, the encoding — is wrapped inside one module of merkv, and no public
  signature exposes it: replacing it is a change inside that module alone.
- **Every message is a value of a type merkv declares**, with its version; no message is assembled by
  hand, and every encoding a signature covers is canonical: one value, one byte string.

**Why:** the machinery behind replication changes; whoever builds on merkv should not have to change
with it. One typed protocol in one place keeps two copies from disagreeing on what a byte means.

**From the philosophy** — T4, T7; G4, G5: a foundation others build on must not shift under them (T4,
G5), and an adapter replaced without anyone noticing keeps storage and overlay pluggable (T7, G4).

### XI. Explicit Errors

Every error of merkv is a variant of its module's error type, and says **what operation failed, on
what, why, and the limit or value involved** — the cause always travels with it, as its source. An
error reaches only the application or a peer of the collection, never anyone else
([NIST-800-53] SI-11).

**Why:** a vague message such as "sync failed" costs a day; one that says "entry of 70 012 bytes over
the limit of 65 536 for key settings/net from peer 4f2a…" costs nothing.

**From the philosophy** — T8; G7: honesty, applied to failure.

### XII. Distrust of Packages

merkv is its own code on established open-source dependencies. **Every package from a package manager
is received with distrust** ([NIST-800-218] PW.4.1): the list of direct dependencies is closed, the
number of locked packages has a ceiling, and lowering that number is a security goal. **Three reasons
admit a dependency, and only these: performance, reliability and simplicity** — a significant gain,
justified in writing, over what our own code would do. The same yardstick decides what leaves. No
dependency comes from a git URL or a registry other than crates.io; the storage engine and the overlay
merkv ships each sit behind a feature an application can turn off.

**Why:** hundreds of third-party packages cannot be audited by anyone, and a small board pays for each
one in flash and memory.

**From the philosophy** — T6, T7, T8; G7: every package fewer is less to carry (T6), less to understand
(T7), and less to attack or trust blindly (T8).

### XIII. The Standards Are Complied With

merkv is anchored in standards and literature and complies with them. Each clause that governs a
domain is checked against the code: it complies, and the requirement says `[implemented]` with its
**Standard** line; it departs, and the code is corrected or the requirement stays `[pending]`. A
departure is never accepted by whoever writes the specification or the code: it goes to the maintainer
with the evidence, and only what the maintainer accepts enters *Accepted Deviations*, with concept,
reason, goal, means and safeguard.

**Why:** a standard is other people's experience, written. Ignoring it without deciding repeats the
mistakes it records.

**From the philosophy** — T8; G7: honesty about departures.

### XIV. Event-Driven, Publish and Subscribe First

merkv is designed **event-driven**, with a preference for **publish and subscribe**. A change — an
entry kept, an entry refused, a neighbour that appeared, a drift found — is published when it happens;
every collection is offered as a subscription that delivers the whole collection first and then each
change. A timer stays only where no event exists — restating a root, retrying —
and never to ask periodically what an event would say. Blocking work — a storage backend's writes
among it — never runs on the asynchronous executor.

**Why:** a system that polls spends work when nothing changed and arrives late when something did.

**From the philosophy** — T7; G5: work only when something happens, and the whole picture at once.

## Hard Rules

They admit no exception, and every plan is checked against each one.

1. **Only the primitives of Principle IX in merkv's own code.** Any other is an exception accepted by
   the maintainer and written in *Accepted Deviations*; what an application plugs in is its own.
2. **No cryptographic implementation without a public audit enters without the maintainer's
   decision**, and none is replaced without asking.
3. **merkv makes no key and opens no connection** (Principle I).
4. **Nothing unchecked is kept** (Principle IV): no entry is stored or applied before its signature,
   its author's right and its value are checked.
5. **Every input from outside has a bound** (Principle VII).
6. **The core does no input or output** (Principle I): storage and overlay are reached only through
   their interfaces.
7. **No private function calls a public function of the same module.** The public interface is a
   thin layer over the private logic, and the private logic does not depend on it.
8. **A function appears after everything it calls.** A file reads top to bottom, from the simple
   pieces to those that assemble them; it is not grouped by visibility nor with divider comments.
9. **Shared state changes through one function.** Every path that produces a new value converges on
   a single point that stores it; finding a value and storing it are separate functions.
10. **Loop state lives in the loop.** Counters, rate-limit stamps and the like are local variables of
    the loop, passed by reference, not global statics.
11. **Every function has a `///` comment stating its intent** — the problem it solves, how it relates
    to its neighbours, and the reason for a choice that is not obvious. A comment that describes
    behaviour that no longer exists is fixed in the same change.
12. **English everywhere.** Code, comments, logs, every text a person reads, and all documentation —
    specifications included — are English.
13. **No Python, except Spec Kit's.** Scripts are POSIX `sh`/`awk`, with no ShellCheck warning at any
    severity; a `disable=` carries its reason on the same line.
14. **Tests use throwaway keys, in a container with no route out.**
15. **A security problem is fixed now, on the branch at hand.** It never stays `[pending]` nor moves
    to a later branch; only the maintainer says one waits.
16. **A branch is cut from `master`, and only the maintainer merges**, with a merge commit. Nothing is
    pushed directly to `master`, and no branch is deleted.
17. **A standard's text never enters the repository.** It is read from `MERKV_STANDARDS_DIR`. Only a
    reference in `specs/standards.md` is cited, and a clause not checked against the full text carries
    the mark `(clause not verified)`.
18. **The specification is alive and has no past.** Each domain's specification says what the system
    does and must do now, in the present tense, edited in place. The past belongs to git.
19. **Specification deviations come first.** The list in `specs/deviations.md` MUST be empty before
    any new feature and before any specification is extended.
20. **Specifications are the *what*; documents are the *how* and the *why*.** Everything fundamental
    is in `specs/`, in full. Where the two disagree, the specification prevails, and the document is
    corrected in the same change.
21. **All development is specification-driven, with Spec Kit — and only so.** No change starts in the
    code, not even a one-line one: it starts in the specification and runs one of the paths of the
    Development Workflow.
22. **Development does not depend on an agent, and no agent advertises itself.** The repository keeps
    nothing that belongs to one agent, nor what Spec Kit generates for it. No tracked file, commit or
    PR description carries an agent's advertisement line; an agent ends its commits with its own
    `Co-Authored-By:` trailer, and nothing more.
23. **No container image holds a downloaded dependency or build output.** merkv has **one build
    image** (`image/Containerfile`), with a pinned Rust; builds run in a container of it, with the
    downloads and the build output mounted from a folder of the repository that git ignores — never a
    named volume. Every image pulled from a registry names its registry and a version.
24. **Every build is incremental, in a container as on the host.** A build with nothing changed ends in
    seconds, and a change rebuilds only what depends on it.
25. **Nothing unwritten connects** (Principle VIII). No default names a peer, a server, a relay or an
    entry node; each is reached only when the application names it.

## Development Workflow

### Only through specification, and only through Spec Kit

merkv is developed **only** through Spec-Driven Development (SDD), with
[Spec Kit](https://github.com/github/spec-kit) (Rule 21). It is the most recommended path and the one
that gives the best results: what is asked for is written before it is built, what was built is
checked against what was asked, and nothing the system does is left unwritten.

- **It is said, every time.** Every agent given a request for work says, before starting, that merkv
  is developed only through SDD with Spec Kit, and which of the paths below the request takes.
- **A request that goes around it gets a warning before anything else.** Code before the
  specification, a feature with no requirement, a change of behaviour that leaves the specification
  for later, work done outside Spec Kit's commands: the agent warns that **the repository clearly
  documents that this is not done**; that doing it **may create untracked specification deviations**;
  and that **SDD is the most recommended path and gives the best results**. It then offers the Spec
  Kit path that serves the request.
- **The environment is prepared before the work.** A fresh checkout has no Spec Kit. An agent that
  does not find Spec Kit's commands prepares the checkout for itself — `mise run agent-setup --
  <agent>` — before anything else; if it cannot, it says so and stops.

**All development starts by reading.** Before any change, **this constitution, in full** — its
philosophy and its goals first, for everything after them derives from them —, is read, then the
**specification of the domain the code belongs to**; when the change touches more than one domain, each
one's.

**No commit leaves the specification and the code disagreeing without it being written.** Whoever
changes behaviour changes the specification in the same change.

### Specification deviations come first

A **specification deviation** is a requirement the specification demands and the code does not meet.
It is written in two places that move together: the requirement carries the `[pending]` state in its
domain's specification, and gets a row in [`specs/deviations.md`](../../specs/deviations.md) — **one
deviation per row**, with what the specification requires and what the code does today. (Not to be
confused with a *standards deviation*, Principle XIII.)

- **The deviation list MUST be empty before any new feature** — and before any extension or update
  of a specification. The code first catches up with what is already written.
- **A deviation closes in one of two ways, and only these.** Either the code is fixed until it meets
  the requirement; or the maintainer changes the requirement that deviates — and the code is brought to
  meet the new text **immediately, in the same task and on the same branch**.
- **The row leaves in the same commit in which the requirement's state changes.** There is no
  `[pending]` requirement without a row, nor a row without a `[pending]` requirement.
- **Code that breaks an `[implemented]` requirement is a deviation found:** the requirement goes back
  to `[pending]`, gets its row, and is fixed before anything else.
- **A new feature is born and closes on the same branch.** Its requirements enter as `[pending]` and
  leave `[implemented]` or `[field validation]` before the merge.
- **Only the maintainer opens a deviation on purpose.**

### The paths

All work runs one of these paths, through Spec Kit's commands. There is no change, however small,
outside them.

- **A new feature** runs the whole path: specify → clarify → plan → tasks → analyze → implement →
  converge (`/speckit-specify` → `/speckit-clarify` → `/speckit-plan` → `/speckit-tasks` →
  `/speckit-analyze` → `/speckit-implement` → `/speckit-converge`). The plan starts only after the
  maintainer answers the design questions.
- **Closing a deviation** starts at the plan and follows the same path: plan → tasks → analyze →
  implement → converge.
- **A fix** runs assess → fix → test (`/speckit-bug-assess` → `/speckit-bug-fix` →
  `/speckit-bug-test`). The domain's specification is read first, and corrected in the same change
  when the fix makes it false.
- **A refactor** runs plan → tasks → implement, against the specification the domain already has.
- **An idea not yet known to be worth specifying** goes first through assessment
  (`/speckit-assess-intake` → `-research` → `-define` → `-shape` → `-decide`).

### What every specification carries

- **Every specification carries the *what*, in full.** The *how* and the *why* live in `docs/`.
- **Every specification has the shape of Spec Kit's template** — its sections, in its order — and the
  quality checklist in `checklists/requirements.md`. The template in use is the one in
  `.specify/templates/overrides/`.
- **A specification says what, not with what.** Technology stays in a specification only where
  naming it is the clearest way to state the rule — the format that crosses the system's boundary, the
  security parameter, the cryptographic primitive —, and each domain's quality checklist lists those
  places. **That list is meant to shrink.**
- **Every functional requirement carries a state** — `[implemented]`, `[pending]` or
  `[field validation]` — and the trace to the standard, the code and the test. What only a real
  network or a real device confirms goes in the domain's `checklists/field.md`.
- **The plan, the tasks and the reports are kept**, as Spec Kit leaves them; in the PR that closes the
  work, the plan and the tasks move to `specs/NNN-domain/features/<number>-<name>/`.
- **Before every commit that touches code:** `mise run test`, `mise run lint` and `mise run clippy`.

## Governance

This constitution prevails over any other practice of merkv. Only the maintainer amends it, and an
amendment goes through the same review path as code.

**Everything derives from the philosophy.** No principle enters this constitution without its
reasoning from the philosophy: the tenets and the goals it serves, named, and why it serves them,
written beside it. No goal enters without the tenets that motivate it. A principle whose reasoning no
longer holds is changed or removed; and when a tenet changes, every goal and principle that cites it is
reviewed in the same amendment. Every plan says which goals its feature serves, and through which
tenets.

The version follows semantic versioning: **MAJOR** when a tenet, a goal, a principle or a rule is
removed or redefined incompatibly; **MINOR** when a tenet, a goal, a principle, a rule or a section is
added or expanded; **PATCH** for clarification and wording.

Every plan carries the *Constitution Check* and the list of *Open Specification Deviations*, and a
violation passes only when justified in *Complexity Tracking* and accepted by the maintainer. The
day-to-day working rules — commands, code conventions, the PR process — are in
[`AGENTS.md`](../../AGENTS.md), which is subordinate to this document.

**Version**: 2.1.0 | **Ratified**: 2026-12-15 | **Last Amended**: 2026-12-26
