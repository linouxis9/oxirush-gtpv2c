/*
   OxiRush
   Copyright 2026 Valentin D'Emmanuele

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

   http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
*/

//! Every value that decodes encodes back to its octets, and through its tree: of each row of each table of
//! clause 7, at the level of the message and one level down, the values of the captures
//! and of go-gtp's vectors, each also with octets of a later release after it and one
//! octet short, and octets of no message (all 0, all 1, counting up) of each length up to
//! 40.

use std::collections::BTreeMap;

use oxirush_gtpv2c::table::{Form, MESSAGE_TYPES, ie_type_info};
use oxirush_gtpv2c::*;

/// The values of each IE type that the captures and the vectors have, at any depth.
fn values() -> BTreeMap<u16, Vec<Vec<u8>>> {
    fn walk(ies: framing::Ies<'_>, out: &mut BTreeMap<u16, Vec<Vec<u8>>>) {
        for ie in ies.flatten() {
            let values = out.entry(ie.ie_type).or_default();
            if values.len() < 8 && !values.iter().any(|v| v == ie.value) {
                values.push(ie.value.to_vec());
            }
            if ie_type_info(ie.ie_type).is_some_and(|info| info.form == Form::Grouped) {
                walk(ie.ies(), out);
            }
        }
    }
    let mut out = BTreeMap::new();
    let files = [
        (include_str!("captures/messages.tsv"), 5),
        (include_str!("vectors/go-gtp.tsv"), 2),
    ];
    for (text, column) in files {
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let octets = hex::decode(line.split('\t').nth(column).unwrap()).unwrap();
            if let Ok((_, _, ies)) = framing::message_ies(&octets) {
                walk(ies, &mut out);
            }
        }
    }
    out
}

/// The contents to try of an IE of `ie_type`.
fn contents(ie_type: u16, values: &BTreeMap<u16, Vec<Vec<u8>>>) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for value in values.get(&ie_type).into_iter().flatten() {
        out.push(value.clone());
        for tail in [
            &[0x01][..],
            &[0x01, 0x02],
            &[0x01, 0x02, 0x03],
            &[0x01, 0x02, 0x03, 0x04],
        ] {
            out.push([&value[..], tail].concat());
        }
        if !value.is_empty() {
            out.push(value[..value.len() - 1].to_vec());
        }
    }
    for length in 1..=40 {
        out.push(vec![0x00; length]);
        out.push(vec![0xff; length]);
        out.push((0..length as u8).collect());
    }
    out
}

fn ie(ie_type: u16, instance: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![ie_type as u8];
    out.extend_from_slice(&(content.len() as u16).to_be_bytes());
    out.push(instance);
    out.extend_from_slice(content);
    out
}

fn message(message_type: u8, ies: &[u8]) -> Vec<u8> {
    let path = matches!(message_type, 1..=3);
    let mut out = vec![if path { 0x40 } else { 0x48 }, message_type];
    let header = if path { 4 } else { 8 };
    out.extend_from_slice(&((header + ies.len()) as u16).to_be_bytes());
    if !path {
        out.extend_from_slice(&[0, 0, 0, 1]);
    }
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(ies);
    out
}

#[test]
fn every_value_that_decodes_encodes_back() {
    let values = values();
    let mut tried = 0;
    let mut problems = Vec::new();
    let mut try_one = |octets: Vec<u8>, what: String| {
        let Ok(message) = Message::decode(&octets) else {
            return;
        };
        tried += 1;
        #[cfg(feature = "tree")]
        {
            let tree = message.to_tree();
            match Message::from_tree(&tree).map(|read| read.encode()) {
                Ok(Ok(again)) if again == octets => {}
                Ok(Ok(_)) => problems.push(format!("{what}: other octets through the tree {tree}")),
                Ok(Err(error)) => {
                    problems.push(format!("{what}: {error:?} through the tree {tree}"))
                }
                Err(error) => problems.push(format!("{what}: {error} through the tree {tree}")),
            }
        }
        match message.encode() {
            Ok(again) if again == octets => {}
            Ok(_) => problems.push(format!("{what}: other octets of {}", hex::encode(&octets))),
            Err(error) => problems.push(format!("{what}: {error:?} of {}", hex::encode(&octets))),
        }
    };
    for info in MESSAGE_TYPES {
        for row in info.table.rows {
            let (ie_type, instance) = row.key;
            for content in contents(ie_type, &values) {
                let what = format!("{} {}", info.table.id, row.name);
                try_one(
                    message(info.message_type, &ie(ie_type, instance, &content)),
                    what,
                );
            }
            // One level down: the IE in each row of the grouped IE of this row
            let Some(table) = row.content else { continue };
            for inner in table.rows {
                for content in contents(inner.key.0, &values) {
                    let grouped = ie(ie_type, instance, &ie(inner.key.0, inner.key.1, &content));
                    let what = format!("{} {} {}", info.table.id, row.name, inner.name);
                    try_one(message(info.message_type, &grouped), what);
                }
            }
        }
    }
    assert!(tried > 100_000, "{tried} messages");
    problems.sort();
    problems.dedup_by_key(|problem| problem.split(':').next().unwrap().to_string());
    assert!(
        problems.is_empty(),
        "{} values:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// A list of values that borrow nothing holds its first value in place, so it is as large
/// as its value and a tag, where a `Vec` takes 24 octets. The largest is that of the
/// PGW-C/SMF FQ-CSID, 32 octets more than a `Vec`, in three messages, each of which its
/// `Body` boxes.
#[test]
#[cfg(target_pointer_width = "64")]
fn a_list_in_place_is_at_most_56_octets() {
    use core::mem::size_of;
    assert_eq!(size_of::<List<FqCsid>>(), 56);
    assert_eq!(size_of::<List<Ebi>>(), 32);
}

/// The owned forms of the octet kinds, `OwnedOctets` and the trait that makes them are
/// named by the crate: a program keeps parts of a message without oxirush-utils.
#[test]
fn a_kept_part_is_named_by_the_crate() {
    struct Kept {
        pco: OwnedPco,
        octets: OwnedOctets,
        rest: OwnedRest,
        extra: Extra,
        ebis: List<Ebi>,
    }
    fn keep<T: IntoOwned>(value: T) -> T::Owned {
        value.into_owned()
    }
    let received = vec![10, 0, 0, 1];
    let kept = Kept {
        pco: keep(Pco::decode(&received).unwrap()),
        octets: keep(Octets::from(&received[..])),
        rest: keep(Rest(Octets::from(&received[..]))),
        extra: Extra::from(&received[..]),
        ebis: [Ebi::new(5)].into(),
    };
    drop(received);
    assert_eq!(kept.pco.0, [10, 0, 0, 1]);
    assert_eq!(
        (kept.octets.len(), kept.rest.0.len(), kept.extra.len()),
        (4, 4, 4)
    );
    assert_eq!(kept.ebis.len(), 1);
    let _: Option<OwnedSecretRest> = None;
}

/// An IP Address of 4 or 16 octets, a PLMN ID in the encoding of TS 36.413, and a number of 1,
/// 2 or 4 octets are values, not octets.
#[test]
fn an_address_a_plmn_and_a_number_are_values() {
    use core::net::{Ipv4Addr, Ipv6Addr};

    fn both<'a, T: Codec<'a> + PartialEq + core::fmt::Debug>(value: T, octets: &'a str) {
        let expected = hex::decode(octets).unwrap();
        let mut written = Vec::new();
        assert!(value.encode(&mut written).is_ok());
        assert_eq!(written, expected);
        assert_eq!(value.encoded_len(), expected.len());
        let decoded = T::decode_with::<Copying>(&expected);
        assert_eq!(decoded, Some(value));
    }
    both(IpAddress::new(Ipv4Addr::new(10, 0, 0, 1)), "0a000001");
    let address = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
    both(IpAddress::from(address), "20010db8000000000000000000000001");
    for octets in ["", "0a0000", "0a00000101"] {
        assert_eq!(IpAddress::decode(&hex::decode(octets).unwrap()), None);
    }

    both(PlmnId::new("208", "93").unwrap(), "02f839");
    both(PlmnId::new("310", "410").unwrap(), "134001");
    let plmn = PlmnId([0x13, 0x40, 0x01]).plmn().unwrap();
    assert_eq!(plmn, identity::Plmn::new("310", "410").unwrap());
    assert_eq!(PlmnId([0xaa; 3]).plmn(), None);

    both(IntegerNumber::from(7u8), "07");
    both(IntegerNumber::from(300u16), "012c");
    both(IntegerNumber::from(300u32), "0000012c");
    both(
        IntegerNumber {
            value: 300,
            size: 3,
        },
        "00012c",
    );
    assert_eq!(IntegerNumber::decode(&[0; 5]), None);
    for wrong in [
        IntegerNumber {
            value: 256,
            size: 1,
        },
        IntegerNumber { value: 1, size: 5 },
    ] {
        assert!(wrong.encode(&mut Vec::new()).is_err());
        assert_eq!(wrong.deviations().len(), 1);
    }
}

/// `check()` knows the size of each number that §8.118 names.
#[test]
fn the_size_of_a_number_is_checked() {
    let texts = |request: ContextResponse<'static>| -> Vec<String> {
        let message = Message::tunnel(1, 1, request);
        let found = message.check().into_iter();
        found
            .map(|deviation| deviation.to_string())
            .filter(|text| text.contains("8.118"))
            .collect()
    };
    assert_eq!(
        texts(ContextResponse::default().with_ue_usage_type(7u8)),
        Vec::<String>::new()
    );
    let found = texts(ContextResponse::default().with_ue_usage_type(7u16));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("expected 1 octet"), "{found:?}");

    // No row has a number of 3 octets
    let mut rows = 0;
    for info in MESSAGE_TYPES {
        for row in info.table.rows.iter().filter(|row| row.key.0 == 187) {
            let octets = message(info.message_type, &ie(187, row.key.1, &[0; 3]));
            let found = Message::decode(&octets).unwrap().check();
            let found = found.iter().filter(|found| found.clause == "8.118").count();
            assert_eq!(found, 1, "{} of {}", row.name, info.table.id);
            rows += 1;
        }
    }
    assert_eq!(rows, 7);
}

/// An IE that is a name or digits prints as its text, and as its octets if it has none.
#[test]
fn a_name_and_digits_print_as_text() {
    let imsi = Imsi::new("208930000000001").unwrap();
    assert_eq!(imsi.to_string(), "208930000000001");
    assert_eq!(format!("{imsi:?}"), "Imsi(\"208930000000001\")");
    let name = "internet.mnc093.mcc208.gprs";
    let apn = Apn::new(name).unwrap();
    assert_eq!(apn.to_string(), name);
    assert_eq!(format!("{apn:?}"), format!("Apn({name:?})"));

    let wrong = Apn(Octets::from(&[9, 0x61][..]));
    assert_eq!((wrong.text(), wrong.to_string()), (None, "0961".into()));
    assert_eq!(format!("{wrong:?}"), "Apn(0961)");
}

/// `Debug` prints no octet of an IE that can hold a key or a password: decoded, kept as it
/// came, or inside a message. The octets here are those of PAP: "user" and "s3cret".
#[test]
fn the_debug_of_an_ie_hides_a_password_and_a_key() {
    macro_rules! shown {
        ($ty:ty, $octets:expr) => {
            format!("{:?}", <$ty>::decode($octets).unwrap())
        };
    }
    let pap = hex::decode("80c0230110010100100475736572067333637265740000").unwrap();
    let shows = |text: &str| {
        // As text, as hexadecimal digits and as a list of numbers
        let marks = ["s3c", "733363", "115, 51, 99"];
        marks.iter().any(|mark| text.contains(mark))
    };
    assert!(shows(&format!("{pap:?}")));
    assert!(shows(&format!("{:?}", RawIe::new(1, 0, &pap[..]))));

    let values = [
        (78, shown!(Pco, &pap)),
        (116, shown!(CompleteRequestMessage, &pap)),
        (118, shown!(FContainer, &pap)),
        (163, shown!(Apco, &pap)),
        (197, shown!(ExtendedProtocolConfigurationOptions, &pap)),
        (103, shown!(MmContextGsmKeyAndTriplets, &pap)),
        (104, shown!(MmContextUmtsKeyUsedCipherAndQuintuplets, &pap)),
        (105, shown!(MmContextGsmKeyUsedCipherAndQuintuplets, &pap)),
        (106, shown!(MmContextUmtsKeyAndQuintuplets, &pap)),
        (108, shown!(MmContextUmtsKeyQuadrupletsAndQuintuplets, &pap)),
        // Nobody but its vendor knows what it holds
        (255, shown!(PrivateExtension, &pap)),
    ];
    for (ie_type, value) in values {
        assert!(value.contains("(23 octets)"), "IE type {ie_type}: {value}");
        let kept = format!("{:?}", RawIe::new(ie_type, 0, &pap[..]));
        assert!(!shows(&kept), "IE type {ie_type}: {kept}");
    }
    // An IE read without decoding it, and the iterator that has it
    let pco = ie(78, 0, &pap);
    let ies = framing::ies(&pco);
    assert_eq!(format!("{ies:?}"), "Ies(27 octets)");
    let slice = format!("{:?}", ies.clone().next().unwrap().unwrap());
    assert!(slice.ends_with("value: 23 octets }"), "{slice}");
    // The vectors of an MM Context
    let vector = Quadruplet {
        xres: pap[..].into(),
        kasme: Key(*b"s3cret, s3cret, s3cret, s3cret, "),
        ..Default::default()
    };
    let vector = format!("{vector:?}");
    assert!(
        !shows(&vector) && vector.contains("xres: 23 octets"),
        "{vector}"
    );
    // An MM Context with fields of their own, a Bearer Context and a PDN Connection, which
    // can contain an F-Container
    for ie_type in [107, 93, 109] {
        let kept = format!("{:?}", RawIe::new(ie_type, 0, &pap[..]));
        assert!(!shows(&kept), "IE type {ie_type}: {kept}");
    }
}

/// The GTPv2-C APN contains both identifiers (§8.6), even when the network name is valid.
#[test]
fn an_apn_requires_an_operator_identifier() {
    assert!(Apn::new("internet").is_err());
    assert!(Apn::new("internet.mnc093.mcc208.gprs").is_ok());
    assert!(Apn::new("internet.operator.example.gprs").is_ok());
    assert!(Apn::new("internet.-bad.example.gprs").is_err());
    assert!(Fqdn::new("internet").is_ok());

    // Retain a label-only APN on input so the caller can inspect or edit it.
    let mut request = CreateSessionRequest::default();
    request.set_access_point_name(Apn::decode(b"\x08internet").unwrap());
    let wire = Message::tunnel(0, 1, request).encode().unwrap();
    let message = Message::decode(&wire).unwrap();
    assert_eq!(message.encode().unwrap(), wire);
    let error = message
        .check()
        .into_iter()
        .find(|deviation| deviation.clause == "8.6")
        .unwrap();
    assert_eq!(error.offending_ie(), Some((71, 0)));
    assert_eq!(error.cause, Some(CauseValue::MandatoryIeIncorrect));
}
