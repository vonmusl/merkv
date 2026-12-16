//! The signer (`specs/002-collections` FR-005): what signs a collection's writes. merkv makes no key:
//! it takes any implementation of [`Signer`], and offers [`KeySigner`] over an Ed25519 key the
//! application hands in. A signer is handed nothing but an entry's signed bytes under their context.

use std::fmt;

use crate::crypto::Secret;
use crate::short;

/// A signer that failed to sign, with its own reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignerError {
    /// The signer's key.
    pub key: [u8; 32],
    /// Why it failed, in the signer's words.
    pub reason: String,
}

impl fmt::Display for SignerError {
    /// Says which signer failed, and why.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the signer {} failed to sign: {}", short(&self.key), self.reason)
    }
}

impl std::error::Error for SignerError {}

/// What signs a collection's writes with an Ed25519 key: a key in memory, a hardware token, a
/// remote service — the application's choice.
pub trait Signer: Send + Sync + 'static {
    /// The Ed25519 public key that verifies this signer's signatures: the writes' author.
    fn public_key(&self) -> [u8; 32];

    /// Signs `message` — always `merkv-entry-v1`, a zero byte and an entry's fields — or says why it
    /// cannot.
    fn sign(&self, message: &[u8]) -> Result<[u8; 64], SignerError>;
}

/// A signer over an Ed25519 secret key the application hands in, wiped from memory when the signer is
/// dropped. It never fails.
pub struct KeySigner {
    secret: Secret,
    public: [u8; 32],
}

impl KeySigner {
    /// The signer of the 32-byte Ed25519 secret `secret`. The signer keeps its own copy, wiped on
    /// drop; the caller's copy stays the caller's to wipe.
    pub fn new(secret: &[u8; 32]) -> KeySigner {
        let secret = Secret::new(secret);
        let public = secret.public();
        KeySigner { secret, public }
    }
}

impl Signer for KeySigner {
    /// The key's public half.
    fn public_key(&self) -> [u8; 32] {
        self.public
    }

    /// Signs with the key.
    fn sign(&self, message: &[u8]) -> Result<[u8; 64], SignerError> {
        Ok(self.secret.sign(message))
    }
}

impl fmt::Debug for KeySigner {
    /// Shows the public key, never the secret.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeySigner").field("public", &short(&self.public)).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto;

    /// The key signer's signatures verify under its public key, and its debug form shows no secret.
    #[test]
    fn a_key_signer_signs_with_its_key() {
        let signer = KeySigner::new(&[9; 32]);
        let signature = signer.sign(b"merkv-entry-v1\0bytes").unwrap();
        assert!(crypto::verify(&signer.public_key(), b"merkv-entry-v1\0bytes", &signature));
        assert!(!format!("{signer:?}").contains("0909"));
    }
}
