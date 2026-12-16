//! What the tests of every module share: a seeded generator of the tests' own and entries signed by
//! throwaway keys (constitution, rule 14). Built only for the tests.

use crate::crypto::Secret;
use crate::entry::{Entry, Stamp, signed_bytes};

/// A seeded generator of the tests' own (research R10): splitmix64, so a failing case runs again
/// from the seed it printed, with no property-testing package.
#[derive(Debug)]
pub(crate) struct Draw(pub(crate) u64);

impl Draw {
    /// The next 64 bits.
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `n`.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// A throwaway key made from one byte repeated.
pub(crate) fn throwaway(byte: u8) -> Secret {
    Secret::new(&[byte; 32])
}

/// An entry signed by the throwaway key `secret`.
pub(crate) fn signed(secret: &Secret, collection: [u8; 32], key: &[u8], stamp: Stamp, value: &[u8]) -> Entry {
    let author = secret.public();
    let signature = secret.sign(&signed_bytes(&collection, key, &author, stamp, value));
    Entry::assemble(collection, key, author, stamp, value, signature).expect("a test entry within its bounds")
}
