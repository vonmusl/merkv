# Encoding

**One value, one byte string: the subset of CBOR an entry is written in, read back only when it is exactly what the writer would have written.**

---

## 💡 About

🧱 merkv writes three kinds of CBOR item (RFC 8949): unsigned integers, byte strings and arrays, each with a definite length, each head in its shortest form (spec 001, FR-002). That is enough for an entry — eight items in an array — and small enough to read in full. No tag, no map, no text, no float, no indefinite length.

🔁 Reading is strict. A head longer than it needs to be, an indefinite length, a reserved value, an item of another type than the one expected, an array of another length, or a byte left after the last item is refused, with the offset where it was found and what was there. A signature covers bytes, so two encodings of one value would be two entries for one meaning; refusing every encoding but the canonical one keeps that from ever happening.

🧪 The tests hold the codec to the examples of RFC 8949, Appendix A, for every item merkv writes, and refuse a longer head for every value that has a shorter one.

🔒 The codec is merkv's own, a few dozen lines, rather than a CBOR crate: a general decoder accepts what merkv must refuse, and a strict one this small is easier to read than to configure (constitution, Principle XII).
