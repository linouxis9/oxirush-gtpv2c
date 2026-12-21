# Changelog

## 0.1.0 - unreleased

The first version. It implements TS 29.274 V19.6.0 (2026-03).

- Encodes and decodes every message of clause 7. A decoded message encodes back
  to the same octets.
- Builds messages with `new()` and `with_` methods, and changes them with
  `set_`, `push_` and `clear_` methods.
- Reads IEs with a method for each. The error names the IE that is missing.
- `Message::check` returns what is wrong with a message: the path, the clause of
  the specification, and the Cause for the answer.
- `Message::decode` borrows from the buffer. `Message::decode_owned` and
  `into_owned()` copy, for a message that you keep.
- Each type that borrows has an alias for its owned form, such as
  `OwnedMessage`.
- `Message::decode_datagram` and `Message::encode_datagram` handle several
  messages in one datagram.
- `framing` reads the IEs of a message without decoding them.
- With the feature `tree`, messages convert to and from JSON trees, and `paths`
  reads and edits them.
- The MM Context of N26 has a field for each key.
- `Debug` prints no key and no password. It prints only the length of an MM
  Context, an F-Container, a PCO, an APCO, an ePCO and a Complete Request Message
  that are kept as octets.
