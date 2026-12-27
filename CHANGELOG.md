# Changelog

## 0.1.0 - unreleased

The first version. It implements TS 29.274 V19.6.0 (2026-03).

- With the `tree` feature, `paths::select`, `row_at`, `set` and `remove`
  accept text or a reusable `tree::Path`.
- Use `framing::check_piggyback` to check a datagram. `Error::MessageLength`
  now includes the carrier type. A wrong overall length gives Cause 105.
- Use `Location::smenb` for the short eNodeB ID flag. `code` holds the
  18-bit or 21-bit ID. `spare` retains ignored bits.
- `check()` distinguishes malformed MM Contexts from absent ones and checks
  the restrictions on old EPS contexts and AMF senders.
- The `inspect` example reads a whole datagram and hides secret fields.
  Use `Message::to_tree()` only when you need the full JSON values.
- The GUTI and Flow QoS IEs have named fields. Use `identity::GutiEps` for
  the complete identity and `with_bitrates` for the four flow rates.
- PTI, Hop Counter, RFSP Index, ULI and TWAN timestamps, Metric, Sequence
  Number and Timer in Seconds now take typed values. The checks report PTI
  255, RFSP indexes outside 1 to 256 and metrics above 100.
- `Apn::new` requires a network and operator identifier. The decoder
  preserves an incomplete APN for inspection and `check()` reports it.
- Adding a bearer keeps all previous occurrences in order, including empty
  or otherwise malformed Bearer Context IEs.
