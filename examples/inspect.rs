//! Prints a datagram and its deviations. The debug view hides secret fields.
//!
//! ```text
//! cargo run --example inspect -- 40010009000001000300010005
//! ```

use oxirush_gtpv2c::{Message, framing};
use std::io::{self, Write};
use std::process::ExitCode;

fn inspect(datagram: &[u8], mut out: impl Write) -> io::Result<bool> {
    let mut decoded = true;
    if let Some(problem) = framing::check_piggyback(datagram) {
        writeln!(out, "{problem}")?;
    }
    for result in Message::decode_datagram(datagram) {
        match result {
            Ok(message) => {
                writeln!(out, "{message:#?}")?;
                for deviation in message.check() {
                    writeln!(out, "{deviation}")?;
                }
            }
            Err(error) => {
                decoded = false;
                writeln!(out, "{error}")?;
            }
        }
    }
    Ok(decoded)
}

fn main() -> io::Result<ExitCode> {
    let Some(octets) = std::env::args()
        .nth(1)
        .and_then(|text| hex::decode(text).ok())
    else {
        eprintln!("usage: inspect HEX");
        return Ok(ExitCode::from(2));
    };
    Ok(if inspect(&octets, io::stdout().lock())? {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[test]
fn the_diagnostic_omits_raw_context_octets() {
    // A one-octet MM Context in a Forward Relocation Request.
    let wire = hex::decode("4885000d00000000000001006b000100ab").unwrap();
    let mut out = Vec::new();
    assert!(inspect(&wire, &mut out).unwrap());
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("MM Context"));
    assert!(!text.contains("171") && !text.contains("\"ab\""));
}

#[test]
fn a_truncated_request_leaves_the_response_visible() {
    let wire = hex::decode("582100080000000100000100485f00090000000100000200").unwrap();
    let mut out = Vec::new();
    assert!(!inspect(&wire, &mut out).unwrap());
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("CreateSessionResponse"));
    assert!(text.contains("invalid Message Length"));
}
