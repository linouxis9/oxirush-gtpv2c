# Changelog

## 0.1.0 - unreleased

The first version. It implements TS 29.274 V19.6.0 (2026-03).

- Every message and IE as a Rust type. A decoded message encodes back to the same octets.
- `message.body::<CreateSessionRequest>()` returns the message of that type, or an error that names
  both messages. `body_mut` returns it to change it.
- `Message::check` reports what breaks the specification, with the clause and the Cause of the
  answer.
- The feature `tree`: messages as JSON trees, and paths to read and edit them.
- The feature `node`: `node::Node` sends requests again, recognizes duplicates, matches responses
  and reports restarted peers. The caller has the socket and the clock.
- The feature `endpoint`: `endpoint::Endpoint` runs a node on a UDP socket with Tokio.
- `framing` reads the IEs of a message without decoding them, and checks a datagram with two
  messages.
- `no_std` with `alloc`, without the default feature `std`.
- The first sequence number of a `Node` is random with the feature `std`, and comes from its restart
  counter without it. A node that starts again soon does not get the answers that its peer kept for
  the requests of the last start.
