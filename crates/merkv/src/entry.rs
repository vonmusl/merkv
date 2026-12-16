//! The entry (`specs/001-entries`): a value for a key, signed by its author and stamped by the copy's
//! clock. This module holds its fields and their bounds, its one encoding, its signature and digest,
//! the order that ranks two entries of one key, the stamp a write takes, the checks an entry passes on
//! its own, and the proof that an author equivocated.
//!
//! An entry has one meaning — a value for its key —, with no kind, no mark of removal and no lifetime
//! (FR-010): a tombstone is a value the application writes and reads as removed.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use crate::encoding::{self, Reader};
use crate::{crypto, hex, key_text, short};

/// The version of the entry's encoding: the only one that exists.
pub const VERSION: u64 = 1;

/// The bound on an entry's whole encoding, checked before a single head is decoded (`Limits`).
pub const MAX_ENCODED: usize = 66 * 1024;

/// The bound on a key, in bytes; a key is never empty.
pub const MAX_KEY: usize = 256;

/// The bound on a value, in bytes; a value may be empty.
pub const MAX_VALUE: usize = 65_536;

/// The bound a future bound is configured within: one hour, in microseconds (`Limits`).
pub const MAX_FUTURE_BOUND: u64 = 3_600_000_000;

/// The context an entry's signature is made under: the bytes a signer is handed start with it.
pub const SIGNED_CONTEXT: &[u8] = b"merkv-entry-v1\0";

/// When an entry was written: microseconds since 1970 and a counter for writes within one
/// microsecond (FR-007). Stamps order by time, then counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Stamp {
    /// Microseconds since 1970, from the writer's clock or the copy's.
    pub time: u64,
    /// Writes in the same microsecond, counted from zero.
    pub counter: u32,
}

impl Stamp {
    /// The stamp of a write (FR-007, FR-008): the larger of the writer's clock, when it is set, and
    /// the copy's clock; above the copy's clock by its time when the writer's is ahead, else by its
    /// counter — and a microsecond later, counter zero, when the counter would pass its maximum. So a
    /// write after seeing an entry always stamps above it, whatever the writer's clock says.
    pub fn next(clock: Stamp, writer: Option<u64>) -> Stamp {
        let time = writer.unwrap_or(0).max(clock.time);
        if time > clock.time {
            return Stamp { time, counter: 0 };
        }
        match clock.counter.checked_add(1) {
            Some(counter) => Stamp { time, counter },
            None => Stamp { time: time.saturating_add(1), counter: 0 },
        }
    }
}

impl fmt::Display for Stamp {
    /// Writes the stamp as its time and counter.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} µs #{}", self.time, self.counter)
    }
}

/// The check an entry failed: the ones it passes on its own (FR-012) and the ones a collection adds
/// (`specs/002-collections` FR-008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Check {
    /// Its size, or a field outside its bound.
    Size,
    /// Its encoding: not the canonical one.
    Encoding,
    /// Its collection: not the one it was offered to.
    Collection,
    /// Its stamp: further ahead of the copy's clock than the future bound.
    Future,
    /// Its signature: does not verify under its author's key.
    Signature,
    /// Its author equivocated for its key, at or above its stamp.
    Equivocation,
    /// The writer policy refused its author on its key.
    Policy,
    /// The validator refused it.
    Validator,
    /// The collection's bounds leave no room for it.
    Bound,
}

impl fmt::Display for Check {
    /// Names the check as the specifications do.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Check::Size => "size",
            Check::Encoding => "encoding",
            Check::Collection => "collection",
            Check::Future => "future bound",
            Check::Signature => "signature",
            Check::Equivocation => "equivocation",
            Check::Policy => "policy",
            Check::Validator => "validator",
            Check::Bound => "bound",
        };
        f.write_str(name)
    }
}

/// The operation on an entry that failed (FR-013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Making the encoding of an entry.
    Encode,
    /// Reading an entry from bytes.
    Decode,
    /// Signing an entry.
    Sign,
    /// Verifying an entry's signature.
    Verify,
    /// Stamping an entry, or holding its stamp to the future bound.
    Stamp,
    /// Comparing an entry with another of its key.
    Compare,
}

impl fmt::Display for Operation {
    /// Names the operation in lowercase, as the error's sentence needs it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Operation::Encode => "encoding",
            Operation::Decode => "decoding",
            Operation::Sign => "signing",
            Operation::Verify => "verifying",
            Operation::Stamp => "stamping",
            Operation::Compare => "comparing",
        };
        f.write_str(name)
    }
}

/// Why an operation on an entry failed, with the limit or value involved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// The encoding is larger than its bound.
    TooLarge { size: usize, limit: usize },
    /// A field is outside its bound.
    Field { field: &'static str, size: u64, min: u64, max: u64 },
    /// A version other than the one that exists.
    Version { found: u64 },
    /// Bytes that are not the canonical encoding.
    Encoding(encoding::Error),
    /// An entry of another collection.
    Collection { found: [u8; 32], expected: [u8; 32] },
    /// A stamp further ahead of the copy's clock than the future bound.
    Future { time: u64, now: u64, bound: u64 },
    /// A signature that does not verify under the author's key.
    Signature,
    /// A stamp at or below an equivocation of the same author for the same key.
    Equivocated { stamp: Stamp },
}

impl fmt::Display for Cause {
    /// Says what was wrong, with the numbers that show it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::TooLarge { size, limit } => write!(f, "{size} bytes in all, over the bound of {limit}"),
            Cause::Field { field, size, min, max } => {
                write!(f, "the {field} is {size}, outside its bound of {min} to {max}")
            }
            Cause::Version { found } => write!(f, "version {found}, where only version {VERSION} exists"),
            Cause::Encoding(error) => write!(f, "not the canonical encoding, {error}"),
            Cause::Collection { found, expected } => {
                write!(f, "of the collection {}, not of {}", short(found), short(expected))
            }
            Cause::Future { time, now, bound } => write!(
                f,
                "stamped at {time} µs, {} µs ahead of the clock's {now}, over the future bound of {bound} µs",
                time - now
            ),
            Cause::Signature => write!(f, "its signature does not verify under its author's key"),
            Cause::Equivocated { stamp } => {
                write!(f, "its author equivocated for its key at {stamp}, and it is not stamped above")
            }
        }
    }
}

/// A failure of an operation on an entry: what failed, on which entry as far as it is known, and why
/// (FR-013).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The operation that failed.
    pub operation: Operation,
    /// The entry's collection, when it is known.
    pub collection: Option<[u8; 32]>,
    /// The entry's key, when it is known.
    pub key: Option<Vec<u8>>,
    /// The entry's author, when it is known.
    pub author: Option<[u8; 32]>,
    /// Why it failed: boxed, so an error stays small on the path that succeeds.
    pub cause: Box<Cause>,
}

impl fmt::Display for Error {
    /// Says what failed on which entry, and why.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} an entry", self.operation)?;
        if let Some(key) = &self.key {
            write!(f, " of key {}", key_text(key))?;
        }
        if let Some(collection) = &self.collection {
            write!(f, " in collection {}", short(collection))?;
        }
        if let Some(author) = &self.author {
            write!(f, " by {}", short(author))?;
        }
        write!(f, " failed: {}", self.cause)
    }
}

impl std::error::Error for Error {
    /// The decoder's error, when the bytes were not canonical.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self.cause.as_ref() {
            Cause::Encoding(error) => Some(error),
            _ => None,
        }
    }
}

/// An entry refused by a check, with the check and the error that says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The check it failed.
    pub check: Check,
    /// What failed, and why.
    pub error: Error,
}

/// The fields of an entry, as a validator sees them (`specs/002-collections` FR-004): its key, value,
/// author and stamp, and its collection. A write is judged in this form before it is signed.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    collection: &'a [u8; 32],
    key: &'a [u8],
    value: &'a [u8],
    author: &'a [u8; 32],
    stamp: Stamp,
}

impl<'a> View<'a> {
    /// The view of fields not yet signed: a write, before its signature.
    pub(crate) fn new(collection: &'a [u8; 32], key: &'a [u8], value: &'a [u8], author: &'a [u8; 32], stamp: Stamp) -> View<'a> {
        View { collection, key, value, author, stamp }
    }

    /// The collection's identifier.
    pub fn collection(&self) -> &[u8; 32] {
        self.collection
    }

    /// The key.
    pub fn key(&self) -> &[u8] {
        self.key
    }

    /// The value.
    pub fn value(&self) -> &[u8] {
        self.value
    }

    /// The author's Ed25519 public key.
    pub fn author(&self) -> &[u8; 32] {
        self.author
    }

    /// The stamp.
    pub fn stamp(&self) -> Stamp {
        self.stamp
    }
}

/// What an entry holds, shared between every copy of the handle.
struct Inner {
    collection: [u8; 32],
    key: Vec<u8>,
    author: [u8; 32],
    stamp: Stamp,
    value: Vec<u8>,
    signature: [u8; 64],
    digest: [u8; 32],
    encoded: Vec<u8>,
}

/// An entry whose fields are within their bounds and whose bytes are its canonical encoding (FR-001,
/// FR-002). Cheap to clone: the fields are shared. Its signature is checked by [`check`] or
/// [`Entry::verify`], never assumed.
#[derive(Clone)]
pub struct Entry(Arc<Inner>);

/// Refuses a field outside its bound (FR-001), naming it, its size and the bound.
fn bounded(field: &'static str, size: u64, min: u64, max: u64) -> Result<(), Cause> {
    if size < min || size > max {
        return Err(Cause::Field { field, size, min, max });
    }
    Ok(())
}

/// Refuses a key or a value outside its bound: the fields whose size the writer chooses.
fn bounded_fields(key: &[u8], value: &[u8]) -> Result<(), Cause> {
    bounded("key", key.len() as u64, 1, MAX_KEY as u64)?;
    bounded("value", value.len() as u64, 0, MAX_VALUE as u64)
}

/// Appends the seven items every encoding of the entry starts with: all its fields but the signature,
/// in the order of the table *The entry*.
fn items(out: &mut Vec<u8>, collection: &[u8; 32], key: &[u8], author: &[u8; 32], stamp: Stamp, value: &[u8]) {
    encoding::unsigned(out, VERSION);
    encoding::bytes(out, collection);
    encoding::bytes(out, key);
    encoding::bytes(out, author);
    encoding::unsigned(out, stamp.time);
    encoding::unsigned(out, u64::from(stamp.counter));
    encoding::bytes(out, value);
}

/// The length of the encoding of an entry with these fields, before it is made: what a write's bound
/// is checked against before anything is signed.
pub(crate) fn encoded_len(key: &[u8], stamp: Stamp, value: &[u8]) -> u64 {
    let byte_string = |length: usize| encoding::head_len(length as u64) + length;
    let size = 1
        + encoding::head_len(VERSION)
        + byte_string(32)
        + byte_string(key.len())
        + byte_string(32)
        + encoding::head_len(stamp.time)
        + encoding::head_len(u64::from(stamp.counter))
        + byte_string(value.len())
        + byte_string(64);
    size as u64
}

/// The bytes a signer signs (FR-003): the context, a zero byte, then the definite array of every
/// field but the signature.
pub(crate) fn signed_bytes(collection: &[u8; 32], key: &[u8], author: &[u8; 32], stamp: Stamp, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(SIGNED_CONTEXT.len() + key.len() + value.len() + 96);
    out.extend_from_slice(SIGNED_CONTEXT);
    encoding::array(&mut out, 7);
    items(&mut out, collection, key, author, stamp, value);
    out
}

/// Reads the fields of an entry from its encoding, refusing a field outside its bound, a version that
/// does not exist and anything not canonical; gives the check each refusal belongs to.
fn read_fields(bytes: &[u8]) -> Result<Inner, (Check, Cause)> {
    let encoding = |error| (Check::Encoding, Cause::Encoding(error));
    let mut reader = Reader::new(bytes);
    reader.array(8).map_err(encoding)?;
    let version = reader.unsigned().map_err(encoding)?;
    if version != VERSION {
        return Err((Check::Size, Cause::Version { found: version }));
    }
    let collection = reader.bytes().map_err(encoding)?;
    let collection: [u8; 32] = collection
        .try_into()
        .map_err(|_| (Check::Size, Cause::Field { field: "collection", size: collection.len() as u64, min: 32, max: 32 }))?;
    let key = reader.bytes().map_err(encoding)?;
    bounded("key", key.len() as u64, 1, MAX_KEY as u64).map_err(|cause| (Check::Size, cause))?;
    let author = reader.bytes().map_err(encoding)?;
    let author: [u8; 32] =
        author.try_into().map_err(|_| (Check::Size, Cause::Field { field: "author", size: author.len() as u64, min: 32, max: 32 }))?;
    let time = reader.unsigned().map_err(encoding)?;
    let counter = reader.unsigned().map_err(encoding)?;
    let counter = u32::try_from(counter)
        .map_err(|_| (Check::Size, Cause::Field { field: "counter", size: counter, min: 0, max: u64::from(u32::MAX) }))?;
    let value = reader.bytes().map_err(encoding)?;
    bounded("value", value.len() as u64, 0, MAX_VALUE as u64).map_err(|cause| (Check::Size, cause))?;
    let signature = reader.bytes().map_err(encoding)?;
    let signature: [u8; 64] = signature
        .try_into()
        .map_err(|_| (Check::Size, Cause::Field { field: "signature", size: signature.len() as u64, min: 64, max: 64 }))?;
    reader.end().map_err(encoding)?;
    Ok(Inner {
        collection,
        key: key.to_vec(),
        author,
        stamp: Stamp { time, counter },
        value: value.to_vec(),
        signature,
        digest: crypto::digest(bytes),
        encoded: bytes.to_vec(),
    })
}

/// Reads an entry from bytes, giving the check a refusal belongs to: the size first, before a single
/// head is decoded, then the fields and the encoding together, as the decoder meets them.
fn decode_checked(bytes: &[u8]) -> Result<Entry, Refused> {
    let failed = |check, cause| Refused {
        check,
        error: Error { operation: Operation::Decode, collection: None, key: None, author: None, cause: Box::new(cause) },
    };
    if bytes.len() > MAX_ENCODED {
        return Err(failed(Check::Size, Cause::TooLarge { size: bytes.len(), limit: MAX_ENCODED }));
    }
    read_fields(bytes).map(|inner| Entry(Arc::new(inner))).map_err(|(check, cause)| failed(check, cause))
}

impl Entry {
    /// The entry whose fields are given and whose signature `signature` is (FR-001, FR-002): its
    /// encoding and digest made here. A key or a value outside its bound is refused, naming it; the
    /// signature is not checked here, but by [`Entry::verify`].
    pub fn assemble(
        collection: [u8; 32],
        key: &[u8],
        author: [u8; 32],
        stamp: Stamp,
        value: &[u8],
        signature: [u8; 64],
    ) -> Result<Entry, Error> {
        bounded_fields(key, value).map_err(|cause| Error {
            operation: Operation::Encode,
            collection: Some(collection),
            key: Some(key.to_vec()),
            author: Some(author),
            cause: Box::new(cause),
        })?;
        let mut encoded = Vec::with_capacity(key.len() + value.len() + 180);
        encoding::array(&mut encoded, 8);
        items(&mut encoded, &collection, key, &author, stamp, value);
        encoding::bytes(&mut encoded, &signature);
        let digest = crypto::digest(&encoded);
        Ok(Entry(Arc::new(Inner { collection, key: key.to_vec(), author, stamp, value: value.to_vec(), signature, digest, encoded })))
    }

    /// Reads an entry from its canonical encoding (FR-001, FR-002), refusing anything larger than its
    /// bound before decoding, any field outside its bound, and any byte the encoder would not have
    /// written. The signature is not checked here.
    pub fn decode(bytes: &[u8]) -> Result<Entry, Error> {
        decode_checked(bytes).map_err(|refused| refused.error)
    }

    /// The collection's identifier.
    pub fn collection(&self) -> &[u8; 32] {
        &self.0.collection
    }

    /// The key.
    pub fn key(&self) -> &[u8] {
        &self.0.key
    }

    /// The value.
    pub fn value(&self) -> &[u8] {
        &self.0.value
    }

    /// The author's Ed25519 public key.
    pub fn author(&self) -> &[u8; 32] {
        &self.0.author
    }

    /// The stamp.
    pub fn stamp(&self) -> Stamp {
        self.0.stamp
    }

    /// The signature.
    pub fn signature(&self) -> &[u8; 64] {
        &self.0.signature
    }

    /// The digest: BLAKE3 of the whole encoding under `merkv-entry-digest-v1` (FR-004).
    pub fn digest(&self) -> [u8; 32] {
        self.0.digest
    }

    /// The canonical encoding: what is signed (but the signature), hashed, stored and carried.
    pub fn encoded(&self) -> &[u8] {
        &self.0.encoded
    }

    /// The fields as a validator sees them.
    pub fn view(&self) -> View<'_> {
        View::new(&self.0.collection, &self.0.key, &self.0.value, &self.0.author, self.0.stamp)
    }

    /// The error of an operation on this entry, naming it.
    pub(crate) fn error(&self, operation: Operation, cause: Cause) -> Error {
        Error {
            operation,
            collection: Some(self.0.collection),
            key: Some(self.0.key.clone()),
            author: Some(self.0.author),
            cause: Box::new(cause),
        }
    }

    /// Checks the signature strictly under the author key the entry carries (FR-003).
    pub fn verify(&self) -> Result<(), Error> {
        let message = signed_bytes(&self.0.collection, &self.0.key, &self.0.author, self.0.stamp, &self.0.value);
        if !crypto::verify(&self.0.author, &message, &self.0.signature) {
            return Err(self.error(Operation::Verify, Cause::Signature));
        }
        Ok(())
    }
}

impl PartialEq for Entry {
    /// Two entries are the same entry when their digests are: the digest covers every byte.
    fn eq(&self, other: &Entry) -> bool {
        self.0.digest == other.0.digest
    }
}

impl Eq for Entry {}

impl Ord for Entry {
    /// The one order of entries of a key (FR-005): the stamp's time, then its counter, then the author
    /// keys and then the digests, as unsigned bytes. No clock is read: two copies that hold the same
    /// two entries rank them alike.
    fn cmp(&self, other: &Entry) -> Ordering {
        (self.0.stamp.time, self.0.stamp.counter, &self.0.author, &self.0.digest).cmp(&(
            other.0.stamp.time,
            other.0.stamp.counter,
            &other.0.author,
            &other.0.digest,
        ))
    }
}

impl PartialOrd for Entry {
    /// The order of [`Ord`].
    fn partial_cmp(&self, other: &Entry) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Debug for Entry {
    /// Shows what tells an entry apart, and the size of its value rather than the value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry")
            .field("key", &key_text(&self.0.key))
            .field("author", &short(&self.0.author))
            .field("stamp", &self.0.stamp)
            .field("value", &format_args!("{} bytes", self.0.value.len()))
            .field("digest", &hex(&self.0.digest[..8]))
            .finish()
    }
}

/// The greater of two entries of one key (FR-006): the one the merge keeps. An identical entry
/// changes nothing, so applying any set of entries in any order, any number of times, leaves the
/// same entry for every key.
pub fn merge(held: Option<&Entry>, arrived: &Entry) -> bool {
    held.is_none_or(|held| arrived > held)
}

/// Checks an entry on its own (FR-012), in the order that refuses at the cheapest check first: its
/// size and fields, its encoding, its collection, its stamp against the future bound — only when the
/// copy has a clock, `now` — and its strict signature. The proofs of equivocation held, the last
/// check, are the collection's.
pub fn check(bytes: &[u8], collection: &[u8; 32], now: Option<u64>, future_bound: u64) -> Result<Entry, Refused> {
    let entry = decode_checked(bytes)?;
    if entry.collection() != collection {
        let cause = Cause::Collection { found: *entry.collection(), expected: *collection };
        return Err(Refused { check: Check::Collection, error: entry.error(Operation::Decode, cause) });
    }
    if let Some(now) = now
        && entry.stamp().time > now.saturating_add(future_bound)
    {
        let cause = Cause::Future { time: entry.stamp().time, now, bound: future_bound };
        return Err(Refused { check: Check::Future, error: entry.error(Operation::Stamp, cause) });
    }
    entry.verify().map_err(|error| Refused { check: Check::Signature, error })?;
    Ok(entry)
}

/// The proof that an author equivocated (FR-011): two entries of one collection, key, author and
/// stamp, with different digests. While a collection holds it, every entry of that author for that
/// key not stamped above it is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    first: Entry,
    second: Entry,
}

impl Proof {
    /// The proof made of two entries, or none when they are not an equivocation; the entries are put
    /// in the order of their digests, so two copies make the same proof.
    pub fn new(a: Entry, b: Entry) -> Option<Proof> {
        let same = a.collection() == b.collection() && a.key() == b.key() && a.author() == b.author();
        if !same || a.stamp() != b.stamp() || a.digest() == b.digest() {
            return None;
        }
        let (first, second) = if a.digest() < b.digest() { (a, b) } else { (b, a) };
        Some(Proof { first, second })
    }

    /// The author that equivocated.
    pub fn author(&self) -> &[u8; 32] {
        self.first.author()
    }

    /// The key it equivocated for.
    pub fn key(&self) -> &[u8] {
        self.first.key()
    }

    /// The stamp both entries carry.
    pub fn stamp(&self) -> Stamp {
        self.first.stamp()
    }

    /// The two entries, in the order of their digests.
    pub fn entries(&self) -> (&Entry, &Entry) {
        (&self.first, &self.second)
    }

    /// Whether this proof refuses `entry`: the same author and key, not stamped above it.
    pub fn refuses(&self, entry: &Entry) -> bool {
        entry.author() == self.author() && entry.key() == self.key() && entry.stamp() <= self.stamp()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::Secret;
    use crate::testing::{Draw, signed};

    /// The collection of the tests.
    const COLLECTION: [u8; 32] = [0xc0; 32];

    /// An entry signed with a fixed throwaway key has these bytes and this digest, decodes back to
    /// itself and verifies; one byte changed anywhere is refused by the decoder or the signature.
    #[test]
    fn an_entry_has_one_encoding_and_one_signature() {
        let secret = Secret::new(&[1; 32]);
        let entry = signed(&secret, COLLECTION, b"net/mtu", Stamp { time: 1_767_225_600_000_000, counter: 2 }, b"1280");
        let encoded = entry.encoded();
        let expected_head = [0x88, 0x01, 0x58, 0x20];
        assert_eq!(&encoded[..4], &expected_head);
        assert_eq!(encoded.len(), 1 + 1 + 34 + 8 + 34 + 9 + 1 + 5 + 66);
        assert_eq!(entry.digest(), crypto::digest(encoded));
        let decoded = Entry::decode(encoded).unwrap();
        assert_eq!(decoded, entry);
        assert_eq!(decoded.key(), b"net/mtu");
        assert_eq!(decoded.value(), b"1280");
        decoded.verify().unwrap();
        for at in 0..encoded.len() {
            let mut tampered = encoded.to_vec();
            tampered[at] ^= 0x01;
            assert!(check(&tampered, &COLLECTION, None, 0).is_err(), "byte {at} changed and still taken");
        }
    }

    /// The order: time, then counter, then author, then digest; an identical entry changes nothing.
    #[test]
    fn entries_order_by_time_counter_author_and_digest() {
        let a = Secret::new(&[1; 32]);
        let b = Secret::new(&[2; 32]);
        let (low, high) = if a.public() < b.public() { (&a, &b) } else { (&b, &a) };
        let at = |time, counter| Stamp { time, counter };
        let early = signed(high, COLLECTION, b"k", at(1, 9), b"x");
        let late = signed(low, COLLECTION, b"k", at(2, 0), b"x");
        assert!(late > early, "time first");
        let first = signed(high, COLLECTION, b"k", at(2, 0), b"x");
        let second = signed(low, COLLECTION, b"k", at(2, 1), b"x");
        assert!(second > first, "then counter");
        let by_low = signed(low, COLLECTION, b"k", at(3, 0), b"x");
        let by_high = signed(high, COLLECTION, b"k", at(3, 0), b"x");
        assert!(by_high > by_low, "then author");
        let one = signed(low, COLLECTION, b"k", at(4, 0), b"one");
        let two = signed(low, COLLECTION, b"k", at(4, 0), b"two");
        assert_eq!(one > two, one.digest() > two.digest(), "then digest");
        assert!(!merge(Some(&one), &one.clone()), "an identical entry changes nothing");
        assert!(merge(None, &one));
    }

    /// Eight authors, sixteen keys, a thousand orders with repeats: every copy keeps the same winner
    /// for every key (SC-001).
    #[test]
    fn every_copy_picks_the_same_winner() {
        let authors: Vec<Secret> = (1..=8).map(|n| Secret::new(&[n; 32])).collect();
        let mut draw = Draw(0x5eed);
        let mut entries = Vec::new();
        for (n, author) in authors.iter().enumerate() {
            for key in 0..16u8 {
                for write in 0..3u64 {
                    let stamp = Stamp { time: 1 + draw.next() % 4, counter: (draw.next() % 2) as u32 };
                    let value = [n as u8, key, write as u8];
                    entries.push(signed(author, COLLECTION, &[key], stamp, &value));
                }
            }
        }
        let mut winners: Option<Vec<Option<Entry>>> = None;
        for _ in 0..1000 {
            let mut copy: Vec<Option<Entry>> = vec![None; 16];
            for _ in 0..entries.len() * 2 {
                let entry = &entries[draw.below(entries.len())];
                let slot = &mut copy[usize::from(entry.key()[0])];
                if merge(slot.as_ref(), entry) {
                    *slot = Some(entry.clone());
                }
            }
            for entry in &entries {
                let slot = &mut copy[usize::from(entry.key()[0])];
                if merge(slot.as_ref(), entry) {
                    *slot = Some(entry.clone());
                }
            }
            match &winners {
                None => winners = Some(copy),
                Some(winners) => assert_eq!(winners, &copy),
            }
        }
    }

    /// No clock, a clock an hour behind, a clock ahead, two writes in a microsecond, the counter's
    /// overflow: each next stamp is above the copy's clock (SC-002).
    #[test]
    fn a_write_after_seeing_another_stamps_above_it() {
        let hour = 3_600_000_000;
        let seen = Stamp { time: 10 * hour, counter: 3 };
        assert_eq!(Stamp::next(seen, None), Stamp { time: 10 * hour, counter: 4 });
        assert_eq!(Stamp::next(seen, Some(9 * hour)), Stamp { time: 10 * hour, counter: 4 });
        assert_eq!(Stamp::next(seen, Some(11 * hour)), Stamp { time: 11 * hour, counter: 0 });
        let full = Stamp { time: 5, counter: u32::MAX };
        assert_eq!(Stamp::next(full, Some(5)), Stamp { time: 6, counter: 0 });
        let mut clock = Stamp::default();
        for _ in 0..1000 {
            let next = Stamp::next(clock, Some(7));
            assert!(next > clock);
            clock = next;
        }
    }

    /// Each check refuses what it is for, naming itself; the cheaper refuses first; a far-future
    /// entry is taken once the clock catches up (SC-003).
    #[test]
    fn only_well_formed_signed_entries_pass() {
        let secret = Secret::new(&[3; 32]);
        let good = signed(&secret, COLLECTION, b"k", Stamp { time: 1_000, counter: 0 }, b"v");
        assert!(check(good.encoded(), &COLLECTION, Some(1_000), 0).is_ok());
        let oversized = vec![0u8; MAX_ENCODED + 1];
        assert_eq!(check(&oversized, &COLLECTION, None, 0).unwrap_err().check, Check::Size);
        let mut long_key = Vec::new();
        encoding::array(&mut long_key, 8);
        encoding::unsigned(&mut long_key, 1);
        encoding::bytes(&mut long_key, &COLLECTION);
        encoding::bytes(&mut long_key, &[b'k'; MAX_KEY + 1]);
        assert_eq!(check(&long_key, &COLLECTION, None, 0).unwrap_err().check, Check::Size);
        let mut longer = good.encoded().to_vec();
        longer.push(0);
        assert_eq!(check(&longer, &COLLECTION, None, 0).unwrap_err().check, Check::Encoding);
        let foreign = signed(&secret, [9; 32], b"k", Stamp { time: 1_000, counter: 0 }, b"v");
        assert_eq!(check(foreign.encoded(), &COLLECTION, None, 0).unwrap_err().check, Check::Collection);
        let ahead = signed(&secret, COLLECTION, b"k", Stamp { time: 1_000 + 301, counter: 0 }, b"v");
        let refused = check(ahead.encoded(), &COLLECTION, Some(1_000), 300).unwrap_err();
        assert_eq!(refused.check, Check::Future);
        assert!(refused.error.to_string().contains("future bound"), "{}", refused.error);
        assert!(check(ahead.encoded(), &COLLECTION, Some(1_001), 300).is_ok(), "taken once the clock caught up");
        assert!(check(ahead.encoded(), &COLLECTION, None, 300).is_ok(), "no clock, no future bound");
        let mut forged = good.encoded().to_vec();
        let last = forged.len() - 1;
        forged[last] ^= 0x80;
        assert_eq!(check(&forged, &COLLECTION, None, 0).unwrap_err().check, Check::Signature);
        let mut both = foreign.encoded().to_vec();
        let last = both.len() - 1;
        both[last] ^= 0x80;
        assert_eq!(check(&both, &COLLECTION, None, 0).unwrap_err().check, Check::Collection, "the cheaper first");
    }

    /// Checking the form and signature of the largest entry takes under a millisecond (SC-004),
    /// reported; asserted only in an optimised build.
    #[test]
    fn checking_the_largest_entry_is_quick() {
        let secret = Secret::new(&[4; 32]);
        let largest = signed(&secret, COLLECTION, &[b'k'; MAX_KEY], Stamp { time: u64::MAX, counter: u32::MAX }, &[7; MAX_VALUE]);
        assert_eq!(largest.encoded().len(), 65_950);
        assert_eq!(encoded_len(largest.key(), largest.stamp(), largest.value()), 65_950);
        let rounds = 50;
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            check(largest.encoded(), &COLLECTION, None, 0).unwrap();
        }
        let each = started.elapsed() / rounds;
        println!("checking the largest entry: {each:?} each");
        if !cfg!(debug_assertions) {
            assert!(each < std::time::Duration::from_millis(1), "{each:?}");
        }
    }

    /// Two entries of one author, key and stamp with different digests make a proof, in one order on
    /// every copy; the proof refuses that author's entries for the key not stamped above it.
    #[test]
    fn an_equivocation_makes_a_proof() {
        let secret = Secret::new(&[5; 32]);
        let other = Secret::new(&[6; 32]);
        let stamp = Stamp { time: 50, counter: 0 };
        let one = signed(&secret, COLLECTION, b"k", stamp, b"600");
        let two = signed(&secret, COLLECTION, b"k", stamp, b"620");
        let proof = Proof::new(one.clone(), two.clone()).unwrap();
        assert_eq!(Proof::new(two.clone(), one.clone()), Some(proof.clone()));
        assert!(Proof::new(one.clone(), one.clone()).is_none());
        assert!(proof.refuses(&signed(&secret, COLLECTION, b"k", Stamp { time: 40, counter: 0 }, b"x")));
        assert!(!proof.refuses(&signed(&secret, COLLECTION, b"k", Stamp { time: 50, counter: 1 }, b"x")));
        assert!(!proof.refuses(&signed(&other, COLLECTION, b"k", stamp, b"x")));
        assert!(!proof.refuses(&signed(&secret, COLLECTION, b"j", stamp, b"x")));
    }
}
