# Changelog

## 0.1.0 - unreleased

The first version. It implements TS 29.274 V19.6.0 (2026-03).

- Use `framing::check_piggyback` to check a datagram. `Error::MessageLength`
  now includes the carrier type. A wrong overall length gives Cause 105.
- Use `Location::smenb` for the short eNodeB ID flag. `code` holds the
  18-bit or 21-bit ID. `spare` retains ignored bits.
- `check()` distinguishes malformed MM Contexts from absent ones and checks
  the restrictions on old EPS contexts and AMF senders.
- The `inspect` example reads a whole datagram and hides secret fields.
  Use `Message::to_tree()` only when you need the full JSON values.
