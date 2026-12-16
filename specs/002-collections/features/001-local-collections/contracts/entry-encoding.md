# Contract: The Entry's Encoding, Version 1

**Specification**: [`specs/001-entries`](../../../../001-entries/spec.md), FR-001 to FR-004, FR-012 ·
**Research**: [R4](../research.md)

One entry, one byte string: the deterministic encoding of RFC 8949 (§4.2.1), for the only subset merkv
writes. What is signed, hashed, stored and — from step 0.2 — carried is this.

## The entry

A definite array of eight items, head `0x88`:

| # | Field | CBOR item | Bound |
|---|---|---|---|
| 0 | version | unsigned integer | `1` |
| 1 | collection | byte string | exactly 32 bytes |
| 2 | key | byte string | 1 to 256 bytes |
| 3 | author | byte string | exactly 32 bytes |
| 4 | time | unsigned integer | µs since 1970, up to 2^64 − 1 |
| 5 | counter | unsigned integer | up to 2^32 − 1 |
| 6 | value | byte string | 0 to 65 536 bytes |
| 7 | signature | byte string | exactly 64 bytes |

The largest entry is 65 950 bytes, under the 66 KiB bound.

## What is signed

`merkv-entry-v1`, one zero byte, then the definite array of items 0 to 6 (head `0x87`), encoded as
above. Ed25519 by the key in item 3.

## The digest

BLAKE3 in key-derivation mode, context `merkv-entry-digest-v1`, over the whole eight-item encoding,
signature included. 32 bytes.

## What the decoder refuses

The decoder takes only what the encoder writes, so a decoded entry is canonical with no second
encoding to compare. It refuses, naming the offset and the cause:

- a head whose argument is not in its shortest form;
- an indefinite length, a tag, a float, a simple value, a negative integer, a text string, a map;
- an array of another length, or an item of another major type than the table's;
- an item out of its bound;
- any byte after the eighth item;
- more than 66 KiB in all — checked before decoding a single head.

## Vectors

The tests carry, for unsigned integers, byte strings and arrays, the examples of RFC 8949 Appendix A,
each encoded and decoded both ways; an entry signed with a fixed throwaway key, with its bytes and its
digest written out; and a non-shortest form of every head, each refused.
