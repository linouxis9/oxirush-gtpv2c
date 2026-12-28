# Changelog

## Unreleased

- `Peer::echo` and `Peer::reply` exchange Echo messages. `EchoPath` tracks
  probe spacing, failure counts and changes to a peer's restart counter.
  `Timeout::Expired` now includes the request's message type.

- Forward Relocation checks report missing EPS PDN Connections on S3 and
  from an MME, missing SGW fields from an MME or an SGSN with an active
  PDN, and missing S1-AP Cause from an MME or AMF. An AMF must use zero
  SGW addresses on N26.
- In a Context Response from an AMF, `Message::check` reports SGW control
  fields and missing or nonzero SGW user-plane addresses on each bearer.
- Create Session checks report a PDN Type that disagrees with the PAA or
  is sent on S2a or S2b. Neither deviation requires a rejection.
- PDN Address Allocation checks cover IPv6 prefixes, assigned interface
  identifiers and extra address bytes on Non-IP and Ethernet connections.
- The ARP and bearer QoS checks report priority level zero.
- `peer::Peer` tracks Create Session, Modify Bearer and Delete Session
  transactions. The caller supplies messages, sockets and a clock.

- Use `pgw_control_plane_f_teid` on both Create Session Request and Create
  Session Response for the PGW control-plane endpoint. The JSON names
  still match Tables 7.2.1-1 and 7.2.2-1.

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
