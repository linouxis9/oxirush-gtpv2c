# Changelog

All notable changes to `oxirush-gtpv2c` are recorded here.

## 0.1.0 - unreleased

The first version, on GitHub and not on crates.io. It implements TS 29.274
V19.6.0 (2026-03):

- Decodes and encodes every message type that has a table of clause 7, byte for
  byte, each IE by its type and instance. An IE that its table does not have is
  kept as its octets in its place.
- Builds a message with `new()`, which takes its mandatory IEs (a list as its
  values), and `with_*()`; changes one in place with `set_*()`, `push_*()` and
  `clear_*()`; reads a message of a type with `message.as_<message>()`, and an IE
  with its accessor, which gives the value of an IE of one field and an error that
  names the IE that a received message lacks. Codes are named values, with `Other`
  for a number that their table does not name.
- `check()` validates a message against the tables of clause 7: mandatory IEs,
  instances of no row, repeated IEs, lengths, the IEs of a rejection, and the
  conditions that the message shows alone. Each deviation has its path, its
  clause and the Cause of the answer.
- With `tree`, a message converts to a tree that prints as JSON, in the order of
  the wire, and reads and edits by path.
- The MM Context of N26 (EPS security context) is laid out field by field, and
  `Debug` prints none of its keys.
- `Debug` prints no octet of an F-Container, which can hold keys, nor of a PCO, an APCO,
  an ePCO and a Complete Request Message, which can hold the password of PAP: it gives
  their length.
- The tests compare the crate with Wireshark 4.6.4's dissector of GTPv2-C, field by
  field, on go-gtp's vectors, the lab captures and the corpora of the fuzz targets, each
  week.
- A decoded message borrows the octets of its IEs from the buffer that it is decoded
  from, and copies none of them: `Message<'a>`. `into_owned()` gives the message of
  `'static`, and each type with a lifetime has an alias of its owned form,
  `OwnedMessage`, `OwnedBody`, `OwnedCreateSessionRequest`, which is `Send + 'static`.
  The crate names `OwnedOctets`, `OwnedRest`, `OwnedSecretRest`, `IntoOwned`, `List`,
  `Extra`, `Plmn` (the PLMN of a Serving Network, a ULI and a Trace Information), and
  `MakeOctets`, `Borrowing` and `Copying` of `Codec::decode_with`, so that a program
  builds and keeps the values of a message without naming oxirush-utils.
- A list of values that borrow nothing holds its first value in place, the extra octets
  of a value take one pointer, and owned octets of up to 22 are kept in place, as
  oxirush-utils 0.6 has them.
- `Message::decode_owned()` decodes a message to keep in one pass, each octet value
  copied as it is read: it takes the allocations of `decode`, where `decode` then
  `into_owned()` allocates the box of the message again. A value implements
  `Codec::decode_with`, whose `MakeOctets` borrows the octets or copies them, and
  `decode` is its borrowing form.
- It takes oxirush-utils 0.6.
- The package `benches` measures the crate beside go-gtp v0.8.12. Against b790b92, the
  last commit before the borrowed decode, medians of ten rounds on one core
  (`benches/README.md`): `decode` of a Create Session Request of a lab takes 0.77 µs in
  place of 0.95 µs. An Echo Request is slower: `decode` takes 78 ns in place of 70 ns,
  and `decode` then read 80 ns in place of 72 ns; its `decode_owned` takes 72 ns. b790b92
  ran in two sets of rounds: each figure is apart from the range of the first and
  overlaps that of the second (`benches/README.md` has the ranges). An
  inference, not measured: an Echo Request holds no octets, so its borrowed and its
  owned decode do the same work, and the gap is likely the layout and inlining of the
  code, not work that the decode adds.
