//! Runs one workload over a fixture or the complete set of captures.
//!
//! The `heap` feature counts allocations and bytes in a single warmed round.
//! See `benches/README.md` for operations, inputs and comparison checks.

use std::hint::black_box;
#[cfg(not(feature = "heap"))]
use std::time::Instant;

use oxirush_gtpv2c::Message;
use oxirush_gtpv2c_benches::{frame, messages, read, read_values};

#[cfg(feature = "heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

/// One round of a workload on the octets of a message, or on the message that they decode
/// to, with `buffer` for `encode_into`.
fn run(workload: &str, octets: &[u8], message: &Option<Message>, buffer: &mut Vec<u8>) -> u64 {
    if workload == "datagram_check" {
        return Message::decode_datagram(black_box(octets))
            .into_iter()
            .map(|part| black_box(part.unwrap().check()).len() as u64)
            .sum();
    }
    let message = message.as_ref().unwrap();
    match workload {
        "frame" => frame(black_box(octets)),
        "decode" => {
            let message = Message::decode(black_box(octets)).unwrap();
            black_box(&message);
            0
        }
        "decode_check" => {
            let message = Message::decode(black_box(octets)).unwrap();
            black_box(message.check()).len() as u64
        }
        "read" => read(&Message::decode(black_box(octets)).unwrap()),
        // A message decoded to keep, which borrows nothing
        "owned" => {
            let message = Message::decode_owned(black_box(octets)).unwrap();
            black_box(&message);
            0
        }
        // A message that is kept after its octets: decoded, then made owned
        "keep" => {
            let message = Message::decode(black_box(octets)).unwrap().into_owned();
            black_box(&message);
            0
        }
        // `message` is owned for this workload
        "clone" => u64::from(black_box(black_box(message).clone()).header.sequence),
        "encode" => black_box(black_box(message).encode().unwrap()).len() as u64,
        "encode_into" => {
            buffer.clear();
            black_box(message).encode_into(buffer).unwrap();
            black_box(&buffer).len() as u64
        }
        "check" => black_box(black_box(message).check()).len() as u64,
        other => panic!("no workload {other}"),
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let (workload, name) = (arguments[1].as_str(), arguments[2].as_str());
    #[cfg(not(feature = "heap"))]
    let rounds = arguments[3].parse::<u64>().unwrap();
    let messages = messages();
    if matches!(workload, "hex" | "verify") {
        assert!(
            matches!(name, "echo" | "csr" | "csresp" | "mbr" | "go-gtp-csr"),
            "only comparison fixtures can be exported"
        );
    }
    let chosen: Vec<(&[u8], Option<Message>)> = messages
        .iter()
        .filter(|(known, _)| {
            if name == "captures" {
                known.starts_with("capture:")
            } else {
                *known == name
            }
        })
        .map(|(_, octets)| {
            let message = match workload {
                "datagram_check" => None,
                "clone" => Some(Message::decode_owned(octets).unwrap()),
                _ => Some(Message::decode(octets).unwrap()),
            };
            (octets.as_slice(), message)
        })
        .collect();
    assert!(!chosen.is_empty(), "no message {name}");
    if matches!(workload, "verify" | "hex" | "sum") {
        for (octets, message) in &chosen {
            let message = message.as_ref().unwrap();
            match workload {
                "hex" => println!("{}", hex::encode(octets)),
                "sum" => println!("{}", read(message)),
                _ => {
                    read_values(message, |name, value| println!("{name} {value}"));
                    println!("wire {}", hex::encode(message.encode().unwrap()));
                }
            }
        }
        return;
    }
    let mut buffer = Vec::new();
    #[cfg(feature = "heap")]
    {
        let _profiler = dhat::Profiler::builder().testing().build();
        // encode_into writes into a buffer that a round before it made large enough
        for (octets, message) in &chosen {
            black_box(run(workload, octets, message, &mut buffer));
        }
        let before = dhat::HeapStats::get();
        for (octets, message) in &chosen {
            black_box(run(workload, octets, message, &mut buffer));
        }
        let after = dhat::HeapStats::get();
        let length: usize = chosen.iter().map(|(octets, _)| octets.len()).sum();
        println!(
            "{workload} {name} {length} octets: {} allocations, {} octets allocated",
            after.total_blocks - before.total_blocks,
            after.total_bytes - before.total_bytes
        );
    }
    #[cfg(not(feature = "heap"))]
    {
        let start = Instant::now();
        let mut sum = 0;
        for _ in 0..rounds {
            for (octets, message) in &chosen {
                sum += run(workload, octets, message, &mut buffer);
            }
        }
        let elapsed = start.elapsed();
        black_box(sum);
        eprintln!(
            "{workload} {name}: {:.0} ns a round (a note)",
            elapsed.as_nanos() as f64 / rounds.max(1) as f64
        );
    }
}
