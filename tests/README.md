# Tests

| Test | Checks |
|---|---|
| `first.rs` | Messages written octet by octet and tree edits by text or parsed path |
| `node.rs` | The node: every request and its response, retransmissions, duplicates, commands, piggybacked requests and restarts |
| `endpoint.rs` | The endpoint on the loopback: lost and repeated datagrams, commands, two nodes that ask each other, full queues, dropped futures and `close` |
| `datagram.rs` | Message lengths, piggybacked pairs and their error responses |
| `spec.rs` | IE types, selected decoder widths, message tables and conditions against TS 29.274 V19.6.0 |
| `captures.rs` | Messages of an Open5GS lab: each encodes back to the same octets, directly and through its tree |
| `vectors.rs` | The same for the test messages of go-gtp v0.8.12 |
| `context.rs` | MM Context alternatives, Forward Relocation on S3, S10, S16 and N26, and SGW fields in Context Responses |
| `layouts.rs` | EPS identity, flow QoS, PTI, RFSP, timestamps, timers and load control |
| `n26.rs` | A Forward Relocation Request with the security context of a UE |
| `owned.rs` | `decode_owned` returns the same message as `decode` |
| `names.rs` | A program can name every type of a message without oxirush-utils |
| `check.rs`, `cause.rs` | Message checks, PDN Type and PAA agreement, and the Cause of the answer |
| `values.rs`, `uli.rs` | Values and their edge cases |
| `allocation.rs` | Allocation counts for captured messages and synthetic EPS contexts |
| `differential.rs` | Values that the crate and Wireshark read differently, with the clause that decides |
| `wireshark.rs` | Writes what the crate reads, for the comparison below |

## Fixtures

| Folder | Content |
|---|---|
| `spec/` | The tables of the specification, written by `extract.py`. `errata.tsv` lists where the crate differs, and why |
| `captures/` | The messages of a lab run against Open5GS v2.8.0 (157f611a5) on 2026-11-15, on S11 and S5. The subscribers are test subscribers of the PLMN 208/93 |
| `vectors/` | The test messages of go-gtp |
| `wireshark/` | The comparison with Wireshark |

## Comparison with Wireshark

`wireshark/compare.py` compares what the crate and tshark 4.6.4 read, field by
field. It fails for a difference that `wireshark/known.tsv` does not explain.
CI runs it each week. To run it:

```sh
python3 tests/wireshark/corpus.py /tmp/corpus.tsv fuzz/seeds
GTPV2C_WIRESHARK_CORPUS=/tmp/corpus.tsv GTPV2C_WIRESHARK_CRATE=/tmp/crate.jsonl \
    cargo test --release --all-features --test wireshark -- --ignored
python3 -I tests/wireshark/compare.py --corpus /tmp/corpus.tsv --crate /tmp/crate.jsonl \
    --mapping tests/wireshark/mapping.tsv --known tests/wireshark/known.tsv --output /tmp/wireshark
```

Add `fuzz/corpus/decode` to the first command to include the messages that the
fuzzer found. In the output folder, `coverage.tsv` lists which fields were
compared.
