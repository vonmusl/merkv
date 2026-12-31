# AGENTS.md

Rules for any coding agent — and any person — working in this repository. This file is the day-to-day guidance; it is subordinate to the constitution at `.specify/memory/constitution.md`, and where the two disagree the constitution wins.

There is deliberately no `CLAUDE.md` in this repository. This file is the only agent-rules file.

---

## Spec-Driven Development, and only that

**This repository is developed ONLY through Spec-Driven Development (SDD), with [Spec Kit](https://github.com/github/spec-kit)** — its commands, its templates and the shape it gives a specification — and through nothing else (constitution, hard rule 21). No change starts in the code, not even a one-line one: it starts in the specification and runs one of [the paths](#the-paths), through Spec Kit's commands.

This binds every agent, on every prompt:

- **State it, every time.** Whenever you are given a request for work in this repository, say — before starting — that the repository is developed only through SDD with Spec Kit, and which path the request takes.
- **Warn before anything else when a request goes around it.** Code before the specification, a feature with no requirement, a change of behaviour that leaves the specification for later, work done outside Spec Kit's commands: before doing anything, tell the user that **this repository clearly documents that it is not to be done**; that doing it **may create untracked deviations from the specification**; and that **SDD is the most recommended way and gives better results**. Then offer the Spec Kit path that serves the request.

---

## Set up your environment first

**Development here is agent-agnostic** (constitution, hard rule 22). Nothing that belongs to one agent is tracked by git — not its folder, not the Spec Kit commands installed in it, not its settings — and **nothing Spec Kit generates is tracked either**. Git tracks only what this project wrote, in the places Spec Kit preserves when it regenerates: the constitution (`.specify/memory/constitution.md`), the template overrides (`.specify/templates/overrides/`) and the git extension's settings (`.specify/extensions/git/git-config.yml`).

A fresh checkout therefore has **no Spec Kit at all**. Before any work, check that the Spec Kit commands are available to you. If they are not:

```bash
mise run agent-setup -- --list        # every agent Spec Kit knows, by key
mise run agent-setup -- <your-key>    # claude, codex, gemini, copilot, cursor-agent, opencode, ...
```

It runs the Spec Kit CLI one-off, at the version pinned in `specs/agent-setup.sh`, and writes the scaffold and the commands for your agent. It needs `mise` and the network, is safe to repeat and changes no tracked file. If it cannot run, say so and stop. Do not work around Spec Kit. How a command is invoked depends on the agent; this file writes `/speckit-<name>`.

**Never commit an agent's folder or an agent-specific file**, and never write an advertisement of an agent — no "Generated with" line — in a tracked file, a commit message or a PR body (constitution, hard rule 22). An agent ends its commits with its own `Co-Authored-By:` trailer, and nothing more.

---

## What this repository is

**merkv** — *Mesh Embedded Replicated Key-Value* — is a replicated key-value store: a library that keeps collections of signed entries on every machine that shares them, and brings the copies together by exchanging only what differs. It is a state-based CRDT — a map of last-writer-wins registers ordered by a hybrid logical clock —, it checks every entry's signature, author and value before keeping it, and it answers a refused write with the entry it holds instead.

Its storage and its overlay are interfaces. It ships an in-memory map and redb for storage, and egregora as the overlay — the only overlay it ships; an application plugs in its own of either (iroh's gossip among the overlays), and its own signer and policies. It shares cygnus's philosophy — free software, no trusted third party, the owner's sovereignty — and serves cygnus's table of members as one of its uses, and the settings and state small devices share as another.

There is no code yet: the domains, one specification each, come under `specs/` as they are specified; `README.md` is the introduction; `docs/` has one document per module — the how and the why — and `docs/organization.md` maps every folder and file and holds the rules that cross modules.

---

## Read before you touch anything

In this order, every time, before exploring code. There is no small-change exemption.

1. **`.specify/memory/constitution.md`, in full — its philosophy and its goals first.** Everything else derives from them, and it is read before any specification.
2. **`specs/deviations.md`** — every requirement the code does not meet yet. If it has a row, that comes before any new feature.
3. **`specs/standards.md`** — the catalogue of standards and references the specifications may cite.
4. **The specification of the domain you are about to change** — `specs/NNN-<domain>/spec.md`. When a change touches several domains, each one's. Do not grep the code to find out what is implemented: the specification says it, and `mise run spec-status` lists what is pending.

Only then read the code the task needs. **The specifications are the source of truth**: they say *what*, in full. `docs/` is the *how* and the *why*. When they disagree, the specification is right and the document is corrected in the same change.

**`docs/` has one document per module**, named after it, and `docs/organization.md`, which maps the repository and holds what crosses modules. A new module gets its document in the same change, a new folder or file its line in `docs/organization.md`, and a change of behaviour corrects the module's document with the specification. A document never holds a requirement: before writing something into one, ask whether it is a *what* — if it is, it goes into the specification, and the document refers to it.

---

## Commands

```bash
mise run test             # every contract (tests/contracts/), then the native suites in the test container
sh tests/run.sh contracts # the contracts alone, no podman needed
mise run check            # cargo check, every target with every feature and every library with none, in the test container
mise run clippy           # cargo clippy, the same targets and features, warnings as errors, in the test container
sh tests/native.sh test <filter>  # the tests whose path holds <filter>, one at a time, with their output
mise run lint             # ShellCheck over every script, at every severity, in a container
mise run spec-status      # every requirement that is not [implemented], by domain, and the open deviation count
mise run agent-setup -- <agent>
```

**Before every commit that touches code: `mise run test`, `mise run lint` and `mise run clippy`.**

The native suites never run on the host: `tests/native.sh` runs them in the build image (`image/Containerfile`, built on first use), fetches the dependencies once into `.build/test/cargo`, and runs the suites with **no network** and **throwaway keys**, keeping the build output in `.build/test/target`. `.build/` is ignored by git.

---

## Specification-driven development

### Everything derives from the philosophy

merkv is built from the top down: the **philosophy** (the constitution's tenets T1–T8, told in prose in `README.md`) → the **goals** (G1–G7, each naming the tenets that motivate it) → the **principles** (each naming the tenets and goals it serves, with its reasoning) → the **specifications** → the **code**. Every layer answers to the one above it:

- A plan opens by saying which goals its feature serves, and through which tenets; a feature that serves no goal is not planned.
- A principle enters the constitution only with its reasoning from the philosophy; one whose reasoning no longer holds is changed or removed, by the maintainer.
- Code no specification asks for comes out; a specification the principles do not allow is changed.
- When a tenet changes, every goal and principle that cites it is reviewed in the same amendment.

### The specification is alive, and has no past

- `specs/NNN-<domain>/spec.md` is **edited in place**. It says, in the present tense, what the system does and what it must do **now**.
- It carries **no history**: no "previously", no dates, no change log. Git is the history.
- **No commit leaves the specification and the code disagreeing.**

### Every functional requirement

```markdown
- **FR-007** `[implemented]` — The system MUST refuse every entry whose value exceeds 64 KiB.
  - **Standard**: [NIST-800-53] SI-10
  - **Code**: `crates/merkv/src/entry.rs`
  - **Test**: `crates/merkv/src/entry.rs`
```

| Part | Rule |
|---|---|
| State | Exactly one of `[implemented]`, `[pending]` (a specification deviation, with its row in `specs/deviations.md`), `[field validation]` (the code does it, and only a real network or device confirms — the item is in `checklists/field.md`) |
| **Standard** | Identifiers from `specs/standards.md` with the clause; `(clause not verified)` when not checked against the full text; `—` when nothing governs it |
| **Code** | Real paths from the repository root; `—` only on a `[pending]` requirement |
| **Test** | Real paths; `no test` when implemented without an automated test; `—` only on `[pending]`. A Rust module's tests live in the module itself (`#[cfg(test)]`), so a **Test** path may be the same file as the **Code** path — the contract checks that a `.rs` test path really holds a test |

Numbering is per domain, and a number is never reused. `tests/contracts/spec-format.sh` checks all of it, and proves itself first on the fixtures in `tests/fixtures/spec/`; its twin in the native suite, `tests/spec_format.rs`, runs the same checks on the same fixtures with the same messages, and a change to one is made to the other in the same commit.

### Specification deviations come first

A **specification deviation** is a requirement the specification demands and the code does not meet: the requirement is `[pending]`, and it has its row in `specs/deviations.md`. The two move together.

- **The deviation list MUST be empty before any new feature starts**, and before any specification is extended. The code catches up with what is written first.
- **A deviation closes in one of two ways**: the code is fixed until it meets the requirement; or the maintainer changes the requirement — and the code is made to comply with the new text immediately, on the same branch.
- **The row leaves in the same commit that changes the requirement's state.**
- **Code that contradicts an `[implemented]` requirement is a deviation you found**: report it with the evidence, put the requirement back to `[pending]`, add its row, and fix it first.
- **Only the maintainer opens a deviation on purpose.**

### The paths

**New feature**: `/speckit-specify` → `/speckit-clarify` → `/speckit-plan` → `/speckit-checklist` (optional) → `/speckit-tasks` → `/speckit-analyze` → `/speckit-implement` → `/speckit-converge`. Planning opens with a **questionnaire of design decisions** for the maintainer; no code is written before the answers.

**Closing a deviation**: `/speckit-plan` → `/speckit-tasks` → `/speckit-analyze` → `/speckit-implement` → `/speckit-converge`, with `SPECIFY_FEATURE_DIRECTORY` naming the domain.

**Fix**: `/speckit-bug-assess` → `/speckit-bug-fix` → `/speckit-bug-test`.

**Refactor**: `/speckit-plan` → `/speckit-tasks` → `/speckit-implement`, against the specification the domain already has.

**An idea not yet worth specifying**: `/speckit-assess-intake` → `-research` → `-define` → `-shape` → `-decide`.

The constitution is amended with `/speckit-constitution`, and only by the maintainer's decision.

### How the Spec Kit commands behave here

- **A feature changes an existing domain's specification**; run `/speckit-specify` with `SPECIFY_FEATURE_DIRECTORY=specs/NNN-<domain>` and edit `spec.md` in place. A new directory only for a genuinely new domain.
- **Plans and tasks are kept**: while the work is in flight they sit at the root of the domain directory; in the PR that closes the work they move to `specs/NNN-<domain>/features/<branch-number>-<slug>/` (`git mv`). A feature that touches several domains keeps them in its main domain's directory.
- **A specification has the shape of the Spec Kit template** in `.specify/templates/overrides/`, and Spec Kit's quality checklist in `checklists/requirements.md`, which declares where technology is named and why. That list is meant to shrink.
- **`checklists/field.md` is not a gate.** `/speckit-implement` leaves it out of its count of open boxes.
- **Spec Kit is pinned in one place**, `specs/agent-setup.sh`: its version, the commit its release tag names (never the tag, which can move), the exact `uv` that fetches it, and the date the Python packages it needs are taken as of.

### Standards

- **Cite only what is in `specs/standards.md`**, by its identifier. A reference that is not there is added to the catalogue first.
- **The texts are never in a repository.** They are read from `MERKV_STANDARDS_DIR`. If the variable is unset or a text is missing, ask the maintainer; never cite a clause from memory as if it had been read.
- **A standards deviation is never decided on your own**: put it to the maintainer with the clause, what the code does (`file:line`) and what compliance would take.

---

## Coding conventions

These are the constitution's hard rules, with the detail an author needs.

- **merkv makes no key and opens no connection** (Principle I, hard rule 3). It signs through the signer the application hands it, and talks only to the peers its overlay hands it; who a peer is, and whether it may take part, is the overlay's and the application's to decide.
- **The core does no input or output** (hard rule 6). It takes messages and storage results in, and gives messages and storage requests out; the storage backends and the overlay adapters do the outside world's work, each behind its interface and its feature.
- **Nothing unchecked is kept** (hard rule 4). An entry is stored or applied only after its signature, its author's right to the key and its value are checked; a refused entry is counted and answered.
- **One order, written once** (Principle III). The winner of a key is the greatest entry by stamp, author key and digest, in that order; the stamp is a hybrid logical clock. No other code ranks entries.
- **Errors are typed and explicit.** Each module has one error enum (`thiserror`); every failure is a variant. Each message says **what operation failed, on what, why (the cause is carried as the source and shown), and the limit or value involved**. `anyhow` is not a dependency of the library.
- **Cryptography only through merkv's own modules**, and only with the primitives of Principle IX: Ed25519 for the signature of every entry, BLAKE3 for digests and the nodes of every tree, each under a context of its own. A signer or verifier the application plugs in is its own.
- **No cryptographic implementation is added or replaced without asking the maintainer first**, with its audit status (Principle IX). An unaudited one is an Accepted Deviation of the specification that uses it.
- **The library wraps what is complex, opaquely** (Principle X). The storage engine, the overlay, the signature and hash implementations and the encoding are each named only inside their own module, and no public signature exposes any of them.
- **Every input from outside has a bound**: key, value and message sizes, entries per collection, rates per peer, tree depth, repairs at once.
- **No private function calls a public function of the same module.** **A function appears after every function it calls.** **Shared state changes through one function.** **Loop state lives in the loop.**
- **Every function has a `///` comment stating its intent**, how it relates to its neighbours, and the reason for a choice that is not obvious. A comment that describes behaviour that no longer exists is fixed in the same change.
- **Blocking code never runs on the async executor** — a storage backend's writes among it.
- **Events, not polling** (Principle XIV): a change is published when it happens; a timer exists only where no event does.
- **Tests**: a module's unit tests live in it (`#[cfg(test)]`); suites that need sockets live in the crate's `tests/` and run in the test container; structural checks are POSIX `sh` contracts in `tests/contracts/`, ShellCheck-clean. **No Python** but Spec Kit's.

### Security — what every change keeps true

- **A package manager is a security hazard, and every package is distrusted.** Exactly three reasons admit a third-party dependency — **performance, reliability, simplicity** — and only as a significant, written improvement over what our own code would do. The same three questions decide what leaves. No git URL in `Cargo.toml`, and no registry but crates.io.
- **One build image, and no dependency or build output in it** (hard rule 23). `image/Containerfile` is the build image: a pinned Alpine with its packages and rustup with the pinned Rust. No image runs `cargo fetch` or compiles merkv: builds mount cargo's downloads and the build output from `.build/`, never a named volume.
- **Every build is incremental, in a container as on the host** (hard rule 24).
- **Clean up what is no longer used.** At the end of a task at the latest, remove what the task made and no longer uses: test images, superseded tags of the build image, stopped containers, scratch copies and their build folders. Say what was removed. The maintainer's own images and folders are removed only when they ask.
- **Every image pulled from a registry names its registry and a version** — `docker.io/library/alpine:3.22`, never `alpine:3.22`, `:latest` or `:stable` — and every image the repository builds is `localhost/…`. `tests/contracts/image-pins.sh` reads every `FROM` and every `podman run`, `create`, `pull` and `build --tag` of the scripts.
- **Nothing unwritten connects** (Principle VIII, hard rule 25): no default names a peer, a server, a relay or an entry node; a collection's entries go only to the peers the application names for it; no telemetry.
- **merkv signs; it does not hide** (Principle VIII): secrecy between copies is the overlay's encryption, secrecy at rest the application's or the storage's. A specification that touches either says which.
- **A security issue is fixed on the branch in hand**, never left `[pending]` and never moved to a later branch; only the maintainer says one waits.
- **Tests use throwaway keys in containers with no route out.**

---

## Language

**English only** — code, comments, logs, every text a person reads, and all documentation: `README.md`, `docs/`, `specs/` and `.specify/memory/`.

---

## README style

Every `README.md` follows one pattern: `# title` (the repository name only); in the repository's own `README.md`, three badges under it — `merkv`'s version on crates.io, its documentation on docs.rs and the dependencies' state on deps.rs —, and the logo, aligned left, below them once the repository has one; a bold one-sentence subtitle; `## 📚 Contents` with emoji-prefixed entries and no backticks in its links; `## 💡 About` in prose; one `##` section per topic, with a `---` divider between **every** `##` section. **No bullet lists for descriptive content**: prose paragraphs, each led by a single emoji. Tables for structured data, `>` blockquotes for warnings, numbered lists only for strict sequences, code blocks for every command. No `#####` headings. Files under `docs/` follow the same prose style; specifications follow the Spec Kit template instead.

---

## Pull request process

### Draft first

A PR body is written in English and saved before it is posted, outside this repository, in the `draft-prs/` folder of the workspace that holds this checkout, as `merkv-<branch-with-slashes-as-dashes>.md`.

### Review before writing it

1. Read the full diff (`git diff master..<branch> --stat`, then the diff itself).
2. Read the current state of every changed file, and the `master` version of each for contrast.
3. Find bugs and violations of this file and of the constitution, and fix them before writing the body.

Describe only the net change from `master`'s point of view.

### Structure

1. **Title** — short, emoji-prefixed, one line.
2. **Context and Goal** — the problem, and why it matters.
3. **Glossary** — a beginner-friendly table of every term used. Always present.
4. **Changes in detail** — one subsection per meaningful change, with before/after tables where they help.
5. **Security** — whenever the PR touches signatures, policies, what travels between copies or what is stored: what is protected, and what is not.
6. **Specification and documentation** — which specifications and documents changed.
7. **Summary table** — one row per area; the final state, not the journey.
8. **Next steps** — actionable checkboxes grouped by area, including what only a real network or device can confirm.

The last paragraph states whether the PR can be merged independently of any other work. **The body carries no agent attribution line.**

### Branches and commits

- Branches are **`<type>/NNN-<slug>`** — `feature/`, `fix/`, `docs/`, `refactor/`, `chore/` — and `NNN` is one sequence for the whole repository: `GIT_BRANCH_NAME="feature/$(sh specs/branch-number.sh)-<slug>"`.
- **Every branch is cut from `master`**, never stacked on an unmerged one. **Nothing is pushed to `master`**; the maintainer merges every PR, with a merge commit, and no branch is deleted.
- Auto-commit runs after `/speckit-specify`, `/speckit-plan` and `/speckit-tasks` and stages everything: look at `git status` first.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/), in English, and end with the agent's `Co-Authored-By:` trailer.
