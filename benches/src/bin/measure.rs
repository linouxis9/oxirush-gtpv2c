//! `measure WORKLOAD MESSAGE ROUNDS`: a workload on a message (frame, decode, read, owned,
//! keep, clone, encode, encode_into, check), ROUNDS times, and the time of a round, which
//! is a note and no measurement; with the feature `heap`, the allocations of one round, by
//! dhat.
//! `captures` as MESSAGE runs the workload on each message of the lab's captures in a
//! round.

use std::hint::black_box;
#[cfg(not(feature = "heap"))]
use std::time::Instant;

use oxirush_gtpv2c::Message;
use oxirush_gtpv2c_benches::{frame, messages, read};

#[cfg(feature = "heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

/// One round of a workload on the octets of a message, or on the message that they decode
/// to, with `buffer` for `encode_into`.
fn run(workload: &str, octets: &[u8], message: &Message, buffer: &mut Vec<u8>) -> u64 {
    match workload {
        "frame" => frame(black_box(octets)),
        "decode" => {
            let message = Message::decode(black_box(octets)).unwrap();
            black_box(&message);
            0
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
        // The octets of the message, for go-gtp
        "hex" => {
            println!("{}", hex::encode(octets));
            0
        }
        // The sum of what `read` takes, which go-gtp's `read` of the same message gives too
        "sum" => {
            println!("{}", read(message));
            0
        }
        other => panic!("no workload {other}"),
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let (workload, name) = (arguments[1].as_str(), arguments[2].as_str());
    #[cfg(not(feature = "heap"))]
    let rounds = arguments[3].parse::<u64>().unwrap();
    let messages = messages();
    let chosen: Vec<(Vec<u8>, Message)> = messages
        .iter()
        .filter(|(known, _)| {
            if name == "captures" {
                known.starts_with("capture:")
            } else {
                *known == name
            }
        })
        .map(|(_, octets)| {
            let message = Message::decode(octets).unwrap();
            let message = match workload {
                "clone" => message.into_owned(),
                _ => message,
            };
            (octets.clone(), message)
        })
        .collect();
    assert!(!chosen.is_empty(), "no message {name}");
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
