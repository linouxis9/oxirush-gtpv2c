# Benchmarks

The speed and the allocations of oxirush-gtpv2c, and of
[go-gtp](https://github.com/wmnsk/go-gtp) v0.8.12 on the same messages.

## Historical results

These are medians of ten runs at `86d46d2` and allocation counts for that
revision. The comparison below now checks the values read by both programs
and the bytes they encode. Run that check before collecting new timings.

| Message | | `frame` | `decode` | `read` | `owned` | `keep` | `encode` | `encode_into` | `check` |
|---|---|---|---|---|---|---|---|---|---|
| echo | this crate | 0.06 µs, 0 | 0.08 µs, 1 | 0.08 µs, 1 | 0.07 µs, 1 | 0.10 µs, 2 | 0.06 µs, 1 | 0.04 µs, 0 | 0.07 µs, 0 |
| | go-gtp |  | 0.27 µs, 4 | 0.27 µs, 4 |  |  | 0.28 µs, 2 | 0.25 µs, 1 |  |
| csr | this crate | 0.35 µs, 0 | 0.77 µs, 2 | 0.81 µs, 2 | 0.77 µs, 2 | 1.3 µs, 3 | 0.56 µs, 1 | 0.54 µs, 0 | 1.4 µs, 0 |
| | go-gtp |  | 3.2 µs, 26 | 3.6 µs, 27 |  |  | 4.5 µs, 2 | 4.4 µs, 1 |  |
| csresp | this crate | 0.24 µs, 0 | 0.64 µs, 4 | 0.66 µs, 4 | 0.64 µs, 4 | 1.0 µs, 5 | 0.43 µs, 1 | 0.40 µs, 0 | 0.77 µs, 0 |
| | go-gtp |  | 2.0 µs, 17 | 2.2 µs, 17 |  |  | 3.3 µs, 2 | 3.1 µs, 1 |  |
| mbr | this crate | 0.09 µs, 0 | 0.24 µs, 2 | 0.24 µs, 2 | 0.24 µs, 2 | 0.51 µs, 3 | 0.14 µs, 1 | 0.11 µs, 0 | 0.46 µs, 0 |
| | go-gtp |  | 0.78 µs, 8 | 0.85 µs, 8 |  |  | 0.90 µs, 2 | 0.88 µs, 1 |  |
| go-gtp-csr | this crate | 0.40 µs, 0 | 0.87 µs, 2 | 0.90 µs, 2 | 0.86 µs, 2 | 1.5 µs, 3 | 0.62 µs, 1 | 0.58 µs, 0 | 1.5 µs, 0 |
| | go-gtp |  | 3.6 µs, 30 | 4.3 µs, 32 |  |  | 5.1 µs, 2 | 4.9 µs, 1 |  |
| captures | this crate | 223 µs, 0 | 672 µs, 2,816 | 704 µs, 2,816 | 685 µs, 2,816 | 1.17 ms, 4,334 |  |  |  |

`clone()` of an owned message:

| echo | csr | csresp | mbr | go-gtp-csr |
|---|---|---|---|---|
| 0.04 µs | 0.54 µs | 0.49 µs | 0.33 µs | 0.69 µs |

| Measured on | |
|---|---|
| Processor | One core of an Intel Xeon E5-2680 v4 (2.4 GHz), in a KVM virtual machine |
| Software | Linux 7.0, Rust 1.100.0, Go 1.27.4 |
| Date | 2026-12-19, at commit 86d46d2 |

Both programs ran in turns, about half a second for each result. The ten times
of a result differ by at most 15 % for 52 of the 70 results, and by at most
35 % for the others. The times of go-gtp and of this crate never overlap.

## Messages

| Name | Message | Octets |
|---|---|---|
| `echo` | An Echo Request | 13 |
| `csr` | A Create Session Request of an Open5GS v2.8.0 lab | 203 |
| `csresp` | The Create Session Response of the lab | 126 |
| `mbr` | A Modify Bearer Request of the lab | 34 |
| `go-gtp-csr` | The Create Session Request of the tests of go-gtp | 241 |
| `captures` | All 1,518 messages of the lab, S11 and S5 | |
| `eps` | Synthetic Forward Relocation Request with a minimal EPS context | 109 |
| `eps-full` | The request with five vectors, optional fields and an old context on S10 | 454 |
| `bad-group` | Modify Bearer Request with a truncated IE in a bearer | 20 |
| `pair` | Create Bearer Response carrying a Modify Bearer Request | 54 |

## Operations

| Name | This crate | go-gtp |
|---|---|---|
| `frame` | Walks the IEs without decoding them | |
| `decode` | `Message::decode` | `message.Parse` |
| `read` | `decode`, then reads the values that an MME or an SGW needs | `message.Parse`, then the same values |
| `owned` | `Message::decode_owned` | |
| `keep` | `decode`, then `into_owned()` | |
| `clone` | `clone()` of an owned message | |
| `encode` | `Message::encode` | `MarshalTo` into a new buffer |
| `encode_into` | `Message::encode_into`, into the same buffer each time | `MarshalTo` into the same buffer each time |
| `check` | `Message::check` | |
| `decode_check` | Decodes and checks one message | |
| `datagram_check` | Decodes and checks each message of a datagram, including `pair` | |

This crate decodes typed values during `decode`. go-gtp delays many reads
until the application asks for each value. The `read` workload takes selected
fields, including the sequence number, tunnel endpoints and bearer data.
For identities, APN and PCO it reads the length and first octet.

## Run the benchmarks

Run these commands in `benches/`. The comparison checks the five shared
fixtures before timing. An accessor error, a different field value or
different encoded bytes fails the check. It compares each field in
occurrence order.

```sh
cargo build --release
(cd compare/go-gtp && go build -o ../../target/release/go-gtp .)
python3 compare/verify.py
```

The Rust program takes the operation, input name and number of rounds.
For go-gtp, pass the number of rounds and the input in hexadecimal.

```sh
target/release/measure read csr 1000000
target/release/go-gtp read 1000000 "$(target/release/measure hex csr 1)"
target/release/measure datagram_check pair 1000000
target/release/measure decode_check bad-group 1000000
```

The `heap` feature counts allocations and bytes in one round after warming
the output buffer. The synthetic contexts and malformed groups are Rust-only
fixtures.

```sh
cargo build --release --features heap
target/release/measure check eps 1
target/release/measure encode eps-full 1
target/release/measure encode_into eps-full 1
```
