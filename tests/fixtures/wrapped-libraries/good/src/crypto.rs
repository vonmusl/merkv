//! The cryptography may name the signature and hash crates.
// ed25519_dalek:: in a comment counts for nothing
use ed25519_dalek::Signature;
fn f() { let _ = blake3::hash(b""); }
