//! The canonical encoding of an entry (`specs/001-entries` FR-002; `contracts/entry-encoding.md`).
//!
//! merkv's own code, for the one subset of RFC 8949 an entry uses: unsigned integers, byte strings and
//! definite arrays, every head in its shortest form (§4.2.1). The decoder takes only what the encoder
//! writes — a longer head, an indefinite length, another major type, another item count or a byte
//! after the end is refused, naming the offset — so whatever it decodes is canonical by construction,
//! with no second encoding to compare (research R4).

use std::fmt;

/// The major type of an unsigned integer.
pub(crate) const UNSIGNED: u8 = 0;

/// The major type of a byte string.
pub(crate) const BYTES: u8 = 2;

/// The major type of an array.
pub(crate) const ARRAY: u8 = 4;

/// Why bytes are not the canonical encoding the decoder expected, and at which byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The offset of the item that broke the rule, from the start of the bytes.
    pub offset: usize,
    /// The rule broken.
    pub cause: Cause,
}

/// The rule a decoded item broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// The bytes end in the middle of an item.
    Truncated,
    /// A head whose argument has a shorter form.
    NotShortest { value: u64 },
    /// An indefinite length (additional information 31).
    Indefinite,
    /// A reserved additional information (28 to 30).
    Reserved { info: u8 },
    /// An item of another major type than the one expected.
    MajorType { expected: u8, found: u8 },
    /// An array of another length than the one expected.
    Count { expected: u64, found: u64 },
    /// Bytes left after the last item.
    Trailing { found: usize },
}

/// Names a major type as RFC 8949 §3.1 does, so that a refusal reads as what was found.
fn major_name(major: u8) -> &'static str {
    match major {
        0 => "an unsigned integer",
        1 => "a negative integer",
        2 => "a byte string",
        3 => "a text string",
        4 => "an array",
        5 => "a map",
        6 => "a tag",
        _ => "a float or simple value",
    }
}

impl fmt::Display for Cause {
    /// Says which rule was broken, in the words of RFC 8949.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Truncated => write!(f, "the bytes end in the middle of an item"),
            Cause::NotShortest { value } => write!(f, "a head whose argument {value} has a shorter form"),
            Cause::Indefinite => write!(f, "an indefinite length"),
            Cause::Reserved { info } => write!(f, "the reserved additional information {info}"),
            Cause::MajorType { expected, found } => {
                write!(f, "{} where {} was expected", major_name(*found), major_name(*expected))
            }
            Cause::Count { expected, found } => write!(f, "an array of {found} items where {expected} were expected"),
            Cause::Trailing { found } => write!(f, "{found} bytes after the last item"),
        }
    }
}

impl fmt::Display for Error {
    /// Says where the rule was broken, and which.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "at byte {}: {}", self.offset, self.cause)
    }
}

impl std::error::Error for Error {}

/// Appends the head of an item of major type `major` whose argument is `value`, in its shortest form
/// (RFC 8949 §4.2.1): the one way to write it.
pub(crate) fn head(out: &mut Vec<u8>, major: u8, value: u64) {
    let major = major << 5;
    if value < 24 {
        out.push(major | value as u8);
    } else if let Ok(value) = u8::try_from(value) {
        out.push(major | 24);
        out.push(value);
    } else if let Ok(value) = u16::try_from(value) {
        out.push(major | 25);
        out.extend_from_slice(&value.to_be_bytes());
    } else if let Ok(value) = u32::try_from(value) {
        out.push(major | 26);
        out.extend_from_slice(&value.to_be_bytes());
    } else {
        out.push(major | 27);
        out.extend_from_slice(&value.to_be_bytes());
    }
}

/// The length of the head [`head`] writes for the argument `value`.
pub(crate) fn head_len(value: u64) -> usize {
    match value {
        0..=23 => 1,
        24..=0xff => 2,
        0x100..=0xffff => 3,
        0x1_0000..=0xffff_ffff => 5,
        _ => 9,
    }
}

/// Appends an unsigned integer.
pub(crate) fn unsigned(out: &mut Vec<u8>, value: u64) {
    head(out, UNSIGNED, value);
}

/// Appends a byte string.
pub(crate) fn bytes(out: &mut Vec<u8>, value: &[u8]) {
    head(out, BYTES, value.len() as u64);
    out.extend_from_slice(value);
}

/// Appends the head of a definite array of `count` items, which the caller appends after it.
pub(crate) fn array(out: &mut Vec<u8>, count: u64) {
    head(out, ARRAY, count);
}

/// Reads items from bytes, refusing anything the encoder would not have written.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// A reader at the start of `bytes`.
    pub(crate) fn new(bytes: &'a [u8]) -> Reader<'a> {
        Reader { bytes, at: 0 }
    }

    /// The error of a rule broken at `offset`.
    fn fail(offset: usize, cause: Cause) -> Error {
        Error { offset, cause }
    }

    /// Takes the next `count` bytes, or refuses bytes that end first.
    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let end = self.at.checked_add(count).filter(|end| *end <= self.bytes.len());
        let Some(end) = end else {
            return Err(Self::fail(self.at, Cause::Truncated));
        };
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    /// Reads a head of major type `major` and gives its argument: the major type is checked first,
    /// so a float or a tag is refused for what it is, then the argument's form.
    fn head(&mut self, major: u8) -> Result<u64, Error> {
        let start = self.at;
        let first = self.take(1)?[0];
        let found = first >> 5;
        if found != major {
            return Err(Self::fail(start, Cause::MajorType { expected: major, found }));
        }
        let info = first & 0x1f;
        let (value, floor) = match info {
            0..=23 => return Ok(u64::from(info)),
            24 => (u64::from(self.take(1)?[0]), 24),
            25 => (u64::from(u16::from_be_bytes(self.take(2)?.try_into().unwrap_or_default())), 0x100),
            26 => (u64::from(u32::from_be_bytes(self.take(4)?.try_into().unwrap_or_default())), 0x1_0000),
            27 => (u64::from_be_bytes(self.take(8)?.try_into().unwrap_or_default()), 0x1_0000_0000),
            31 => return Err(Self::fail(start, Cause::Indefinite)),
            _ => return Err(Self::fail(start, Cause::Reserved { info })),
        };
        if value < floor {
            return Err(Self::fail(start, Cause::NotShortest { value }));
        }
        Ok(value)
    }

    /// Reads an unsigned integer.
    pub(crate) fn unsigned(&mut self) -> Result<u64, Error> {
        self.head(UNSIGNED)
    }

    /// Reads a byte string, refusing one longer than what is left.
    pub(crate) fn bytes(&mut self) -> Result<&'a [u8], Error> {
        let start = self.at;
        let length = self.head(BYTES)?;
        let length = usize::try_from(length).map_err(|_| Self::fail(start, Cause::Truncated))?;
        self.take(length).map_err(|_| Self::fail(start, Cause::Truncated))
    }

    /// Reads the head of a definite array, refusing one of another length than `expected`.
    pub(crate) fn array(&mut self, expected: u64) -> Result<(), Error> {
        let start = self.at;
        let found = self.head(ARRAY)?;
        if found != expected {
            return Err(Self::fail(start, Cause::Count { expected, found }));
        }
        Ok(())
    }

    /// Refuses any byte after the last item.
    pub(crate) fn end(&self) -> Result<(), Error> {
        let left = self.bytes.len() - self.at;
        if left > 0 {
            return Err(Self::fail(self.at, Cause::Trailing { found: left }));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes a lowercase hexadecimal vector of the tests.
    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap()).collect()
    }

    /// RFC 8949 Appendix A, unsigned integers: each encodes to its vector, and decodes back.
    #[test]
    fn unsigned_integers_follow_appendix_a() {
        let vectors: [(u64, &str); 11] = [
            (0, "00"),
            (1, "01"),
            (10, "0a"),
            (23, "17"),
            (24, "1818"),
            (25, "1819"),
            (100, "1864"),
            (1000, "1903e8"),
            (1_000_000, "1a000f4240"),
            (1_000_000_000_000, "1b000000e8d4a51000"),
            (18_446_744_073_709_551_615, "1bffffffffffffffff"),
        ];
        for (value, vector) in vectors {
            let mut out = Vec::new();
            unsigned(&mut out, value);
            assert_eq!(out, unhex(vector), "{value}");
            let mut reader = Reader::new(&out);
            assert_eq!(reader.unsigned(), Ok(value));
            assert_eq!(reader.end(), Ok(()));
        }
    }

    /// RFC 8949 Appendix A, byte strings and arrays: each encodes to its vector, and decodes back.
    #[test]
    fn byte_strings_and_arrays_follow_appendix_a() {
        for (value, vector) in [(&[][..], "40"), (&[1, 2, 3, 4][..], "4401020304")] {
            let mut out = Vec::new();
            bytes(&mut out, value);
            assert_eq!(out, unhex(vector));
            assert_eq!(Reader::new(&out).bytes(), Ok(value));
        }
        let mut out = Vec::new();
        array(&mut out, 0);
        assert_eq!(out, unhex("80"));
        let mut out = Vec::new();
        array(&mut out, 3);
        for value in 1..=3 {
            unsigned(&mut out, value);
        }
        assert_eq!(out, unhex("83010203"));
        let mut out = Vec::new();
        array(&mut out, 25);
        for value in 1..=25 {
            unsigned(&mut out, value);
        }
        assert_eq!(out, unhex("98190102030405060708090a0b0c0d0e0f101112131415161718181819"));
        let mut reader = Reader::new(&out);
        assert_eq!(reader.array(25), Ok(()));
        for value in 1..=25 {
            assert_eq!(reader.unsigned(), Ok(value));
        }
        assert_eq!(reader.end(), Ok(()));
    }

    /// A longer form of every head is refused, naming the offset: the one encoding is the shortest.
    #[test]
    fn a_head_not_in_its_shortest_form_is_refused() {
        for vector in ["1817", "1900ff", "1a0000ffff", "1b00000000ffffffff"] {
            let bytes = unhex(vector);
            let refused = Reader::new(&bytes).unsigned().unwrap_err();
            assert_eq!(refused.offset, 0, "{vector}");
            assert!(matches!(refused.cause, Cause::NotShortest { .. }), "{vector}: {refused}");
        }
        let bytes = unhex("5801aa");
        assert!(matches!(Reader::new(&bytes).bytes().unwrap_err().cause, Cause::NotShortest { value: 1 }));
        let bytes = unhex("9800");
        assert!(matches!(Reader::new(&bytes).array(0).unwrap_err().cause, Cause::NotShortest { value: 0 }));
    }

    /// Everything outside the subset is refused for what it is.
    #[test]
    fn what_the_encoder_never_writes_is_refused() {
        let cases: [(&str, Cause); 7] = [
            ("5f4101ff", Cause::Indefinite),
            ("1c", Cause::Reserved { info: 28 }),
            ("20", Cause::MajorType { expected: UNSIGNED, found: 1 }),
            ("6161", Cause::MajorType { expected: UNSIGNED, found: 3 }),
            ("a0", Cause::MajorType { expected: UNSIGNED, found: 5 }),
            ("c100", Cause::MajorType { expected: UNSIGNED, found: 6 }),
            ("f93c00", Cause::MajorType { expected: UNSIGNED, found: 7 }),
        ];
        for (vector, cause) in cases {
            let bytes = unhex(vector);
            let mut reader = Reader::new(&bytes);
            let refused = if vector.starts_with('5') { reader.bytes().map(|_| ()) } else { reader.unsigned().map(|_| ()) };
            assert_eq!(refused.unwrap_err().cause, cause, "{vector}");
        }
        let bytes = unhex("8201");
        assert_eq!(Reader::new(&bytes).array(3).unwrap_err().cause, Cause::Count { expected: 3, found: 2 });
        let bytes = unhex("0100");
        let mut reader = Reader::new(&bytes);
        reader.unsigned().unwrap();
        assert_eq!(reader.end().unwrap_err(), Error { offset: 1, cause: Cause::Trailing { found: 1 } });
        let bytes = unhex("4401");
        assert_eq!(Reader::new(&bytes).bytes().unwrap_err().cause, Cause::Truncated);
    }
}
