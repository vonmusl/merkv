# Crypto

**Ed25519 for signatures and BLAKE3 for digests, each named in this one module and nowhere else.**

---

## 💡 About

✍️ Signatures are Ed25519, through `ed25519-dalek` 3. Verification is strict (spec 001, FR-003): a signature that is not canonical, or a key of small order, is refused, so that no entry carries two valid signatures and no key verifies a signature it did not make. The one secret merkv ever holds is the key inside the signer it ships ([signer.md](signer.md)), wiped from memory when it is dropped.

🧮 Digests are BLAKE3, through `blake3`, in its key-derivation mode under the context `merkv-entry-digest-v1` (FR-004). BLAKE3 has no public audit; the maintainer accepted it as an Accepted Deviation of spec 001, AD-01.

🧱 Only this module names either crate (Principle X; `tests/contracts/wrapped-libraries.sh`): replacing one is a change here alone.
