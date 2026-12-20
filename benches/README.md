# Benchmarks of oxirush-gtpv2c

A package of its own, which the published crate does not have. `measure` runs one
workload on one message, ROUNDS times, and prints the time of a round; with the feature
`heap`, it counts the allocations of one round with dhat.

```sh
cargo build --release                  # measure
taskset -c 1 target/release/measure decode csr 1000000
cargo build --release --features heap  # measure, counting the allocations of a round
target/release/measure decode csr 1
```

## The messages

- `echo`: an Echo Request with a Recovery, 13 octets.
- `csr`, `csresp` and `mbr`: the first Create Session Request, Create Session Response
  and Modify Bearer Request of S11 in the captures of an EPS lab of Open5GS v2.8.0;
  203, 126 and 34 octets.
- `go-gtp-csr`: the Create Session Request of go-gtp's tests
  (`create-session-req_test.go`), 241 octets.
- `captures`: the 1,518 messages of the lab's captures, S11 and S5, each once a round.

## The workloads

| Workload | What it does |
|---|---|
| `frame` | The IEs walked as slices, grouped IEs included, without decoding |
| `decode` | `Message::decode` |
| `read` | `decode`, then the values that an MME or an SGW takes from the message read |
| `owned` | `Message::decode_owned`: a message decoded to keep, which borrows nothing |
| `keep` | `decode`, then `into_owned()` |
| `clone` | `clone()` of a decoded message made owned |
| `encode` | `Message::encode` of a decoded message |
| `encode_into` | `Message::encode_into` of a decoded message, into a buffer that is cleared and used again |
| `check` | `Message::check` of a decoded message |

`compare/go-gtp/` runs `decode`, `read`, `encode` and `encode_into` with go-gtp v0.8.12:
`decode` is `message.Parse`, which frames every IE and grouped IE and keeps each value as
its octets; `read` is `message.Parse`, then the same values through go-gtp's accessors;
`encode` is `MarshalTo` of the parsed message into a buffer made for it; `encode_into`
is `MarshalTo` into one buffer that each round uses again. It prints the allocations
that the Go runtime counts for a round.

```sh
cd compare/go-gtp && go build -o go-gtp . && cd ../..
taskset -c 1 compare/go-gtp/go-gtp read 1000000 HEX
target/release/measure hex csr 1   # the octets of a message, as HEX
```

## At 86d46d2

The time of a round and the allocations of a round, taken on 2026-12-19 at 86d46d2
with Rust 1.100.0 and Go 1.27.4, on core 2 of an Intel Xeon E5-2680 v4 (Broadwell,
2.4 GHz; a KVM guest bound to NUMA node 0; Linux 7.0): `measure` for the times, with
the feature `heap` for the allocations, and go-gtp of the same octets. Every cell ran
once a round, for about half a second, in turns with the others, ten rounds: a time is
the median of the ten. The ten runs of 52 of the 70 cells were within 15 % of each
other, and those of the others within 35 % (`owned` of csr); for every cell that go-gtp
has, its ten times and this crate's do not overlap. The allocations are exact. A cell is
the time of a round, then its allocations.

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

`clone()` of an owned message takes 0.04 µs for echo, 0.54 µs for csr, 0.49 µs for
csresp, 0.33 µs for mbr and 0.69 µs for go-gtp-csr, with the allocations of `owned`.

`decode` allocates the box of the message and each list of grouped IEs or of values
that borrow octets; it borrows each octet string from the octets that it decodes.
`owned` copies the octets as it reads them, in place up to 22 octets, and allocates as
`decode` does for these messages. `keep` allocates the box of the message a second time.
`encode` allocates once, as it computes the length first, and `check` allocates nothing
for a message without a deviation.

Against b790b92, the last commit before the borrowed decode, in other rounds on the same
core: `decode` of csr takes 0.77 µs in place of 0.95 µs, with 2 allocations and
3,200 octets in place of 2 and 4,240, and the captures take 672 µs in place of 730 µs,
with 2,816 allocations in place of 2,823. b790b92 ran in two sets of rounds, other than
those of 86d46d2. At 86d46d2 echo is slower, and mbr as fast within the spread:

| Workload | 86d46d2 | b790b92, first rounds | b790b92, second rounds |
|---|---|---|---|
| `decode`, echo | 78 ns (77–80 ns) | 71 ns (69–73 ns) | 70 ns (69–86 ns) |
| `decode`, then read, echo | 80 ns (77–91 ns) | 71 ns (68–74 ns) | 72 ns (69–82 ns) |
| `decode`, mbr | 238 ns (235–260 ns) | 232 ns (228–248 ns) | 229 ns (228–245 ns) |
| `decode`, then read, mbr | 242 ns (240–253 ns) | 238 ns (237–248 ns) | 238 ns (237–241 ns) |

For echo, each figure of 86d46d2 is apart from the first range and overlaps the second;
for mbr, each overlaps both. `decode_owned` of echo takes 72 ns (70–92 ns). An
inference, not measured: echo holds no octets, so its borrowed and its owned decode do
the same work, and the gap between them and against b790b92 is likely the layout and
inlining of the code, not work that the decode adds. In three runs of `perf stat` each
on the same core, echo at 86d46d2 takes fewer instructions than at b790b92: 559 against
563 for `decode`, and 577 against 580 for `decode` then read.
