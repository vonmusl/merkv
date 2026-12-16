# Signer

**What signs a copy's writes: the application's, or the one merkv ships over a key the application hands in.**

---

## 💡 About

✍️ A signer has a public key and signs bytes (spec 002, FR-005). merkv hands it only `merkv-entry-v1`, a zero byte, and an entry's signed bytes, never anything else, so a signer that refuses every other message loses nothing. A signer can be a key in memory, a hardware token or a call to another process; its failure fails the write, with the signer's reason, and the write's stamp is never given again.

🔑 `KeySigner` ships: it takes a 32-byte Ed25519 secret, makes no key of its own, and wipes the secret from memory when it is dropped; neither display nor debug formatting writes a byte of it.

🧾 merkv checks every signature it is given under the signer's key before it keeps the entry: a signer that signs with another key is caught, and nothing it made is kept.
