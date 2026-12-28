# Contributing to oxirush-gtpv2c

## Tests

```sh
cargo test --all-features
```

[`tests/README.md`](tests/README.md) says what each test checks. Scripts write
the fixtures:

| Fixtures | Written by | From |
|----------|------------|------|
| `tests/spec/*.tsv` | `tests/spec/extract.py` | TS 29.274 V19.6.0 as .docx, read with `tools/docx_tables.py` of oxirush-utils |
| `tests/captures/messages.tsv` | `tests/captures/extract.py` | A capture of a lab run of Open5GS v2.8.0 |
| `tests/vectors/go-gtp.tsv` | `tests/vectors/extract.py` | The tests of go-gtp v0.8.12 |

`tests/spec/errata.tsv` lists where the crate differs from the text of the
specification, and why. `python3 tests/spec/draft.py .` writes
`src/registry_tables.rs`, `src/ie_types.rs`, `src/message_types.rs` and
`src/values_octets.rs` from the fixtures. Change the fixtures or the script,
not these files.

## Fuzzing

```sh
mkdir -p fuzz/corpus/decode && cp fuzz/seeds/* fuzz/corpus/decode/
cargo +nightly fuzz run decode -- -max_total_time=60
```

The targets of [cargo-fuzz](https://crates.io/crates/cargo-fuzz):

| Target | Tests |
|--------|-------|
| `decode` | Any octets decode or fail. A decoded message encodes to the same octets |
| `owned` | `decode_owned` gives the same message as `decode` |
| `tree` | A message converted to a tree and back has the same IEs |
| `paths` | Any path and any value, on the tree of a message |

`fuzz/seeds.py` writes the seeds from the fixtures. CI runs each target for a
minute at each push, and for longer each day.

## Pull requests

Add a test for what you change, and sign off your commits
(`git commit -s`). By contributing you agree to the
[Developer Certificate of Origin](https://developercertificate.org/). To report
a vulnerability, see [SECURITY.md](SECURITY.md).
