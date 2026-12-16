//! The cryptography of merkv's own code, wrapped (constitution, Principle X): Ed25519 by
//! ed25519-dalek 3, verified strictly (research R2), and BLAKE3 in key-derivation mode (research R3;
//! `specs/001-entries` AD-01). No type of either crate leaves this module, so replacing one is a
//! change here alone.

use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};

/// The context of an entry's digest (`specs/001-entries` FR-004).
const DIGEST_CONTEXT: &str = "merkv-entry-digest-v1";

/// The digest of an entry's whole encoding, signature included: BLAKE3 under its own context, so no
/// other use of BLAKE3 can produce the same 32 bytes from the same input.
pub(crate) fn digest(encoded: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_derive_key(DIGEST_CONTEXT);
    hasher.update(encoded);
    *hasher.finalize().as_bytes()
}

/// Whether `signature` is `author`'s Ed25519 signature of `message`, verified strictly (RFC 8032
/// §5.1.7): a key that is not a valid point, or of small order, and a signature whose scalar is not
/// below the group order, never verify — so no entry has two valid signatures.
pub(crate) fn verify(author: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(author) else {
        return false;
    };
    key.verify_strict(message, &Signature::from_bytes(signature)).is_ok()
}

/// An Ed25519 secret key held for signing; ed25519-dalek wipes it when it is dropped.
pub(crate) struct Secret(SigningKey);

impl Secret {
    /// The key whose 32-byte secret is `secret`, as the application handed it in.
    pub(crate) fn new(secret: &[u8; 32]) -> Secret {
        Secret(SigningKey::from_bytes(secret))
    }

    /// The public key that verifies this key's signatures.
    pub(crate) fn public(&self) -> [u8; 32] {
        self.0.verifying_key().to_bytes()
    }

    /// Signs `message`.
    pub(crate) fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.0.sign(message).to_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A signature verifies under its key and over its message, and under nothing else.
    #[test]
    fn a_signature_verifies_only_where_it_was_made() {
        let secret = Secret::new(&[7; 32]);
        let other = Secret::new(&[8; 32]);
        let signature = secret.sign(b"message");
        assert!(verify(&secret.public(), b"message", &signature));
        assert!(!verify(&other.public(), b"message", &signature));
        assert!(!verify(&secret.public(), b"messagf", &signature));
    }

    /// A key of small order is refused even with a signature that verifies under the loose rule: the
    /// identity point with an all-zero signature.
    #[test]
    fn a_key_of_small_order_never_verifies() {
        let mut identity = [0u8; 32];
        identity[0] = 1;
        let mut signature = [0u8; 64];
        signature[0] = 1;
        assert!(!verify(&identity, b"anything", &signature));
    }

    /// The digest is BLAKE3 under the entry's context, not plain BLAKE3.
    #[test]
    fn the_digest_is_bound_to_its_context() {
        assert_ne!(digest(b"entry"), *blake3::hash(b"entry").as_bytes());
        assert_eq!(digest(b"entry"), digest(b"entry"));
    }
}
