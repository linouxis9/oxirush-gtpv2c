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

//! The spare bits of a Cause (§8.4), and the Cause that `check()` gives for an IE that is
//! too short (§7.7.7).

use oxirush_gtpv2c::*;

fn spare(octets: &str) -> bool {
    let cause = Cause::decode(&hex::decode(octets).unwrap()).unwrap();
    cause
        .deviations()
        .iter()
        .any(|d| d.kind == DeviationKind::SpareBits)
}

#[test]
fn the_spare_bits_of_a_cause() {
    // Request accepted, its flags as they are
    assert!(!spare("1000"));
    assert!(!spare("1007"));
    // Bit 4 of octet 6, with no offending IE
    assert!(spare("1008"));
    // An offending IE of instance 15, and one of a spare bit set
    assert!(!spare("10000a00000f"));
    assert!(spare("10000a000010"));
}

/// What `check()` finds for the IE `name` of a message: the kind, the clause and the Cause.
fn found(
    message_type: u8,
    ies: &str,
    name: &str,
) -> (DeviationKind, &'static str, Option<CauseValue>) {
    let ies = hex::decode(ies).unwrap();
    let mut octets = vec![
        0x48,
        message_type,
        0,
        8 + ies.len() as u8,
        0,
        0,
        0,
        1,
        0,
        0,
        1,
        0,
    ];
    octets.extend(ies);
    let mut deviations = Message::decode(&octets).unwrap().check();
    deviations.retain(|deviation| deviation.path.ends_with(name));
    let [found] = &deviations[..] else {
        panic!("not one deviation of {name}: {deviations:?}")
    };
    assert_eq!(found.offending_ie().is_some(), found.cause.is_some());
    (found.kind.clone(), found.clause, found.cause)
}

/// §7.7.7: an IE with fewer octets than its fixed number is an error. If it is a mandatory
/// or a conditional IE of a request, the Cause of the answer is "Invalid length".
#[test]
fn an_ie_shorter_than_its_fixed_octets_is_answered_with_invalid_length() {
    let short = |ie, length| DeviationKind::FixedLength { ie, length };
    let invalid = Some(CauseValue::InvalidLength);
    // A Create Session Request with a Bearer Context, whose mandatory Bearer QoS has 21
    // octets of 22
    let bearer = format!("5d001e004900010005{}{}", "50001500", "00".repeat(21));
    let expected = (short((80, 0), 21), "7.7.7", invalid);
    assert_eq!(found(32, &bearer, "/Bearer Level QoS"), expected);
    // Its conditional AMBR has 4 octets of 8, then none
    let ambr = "/Aggregate Maximum Bit Rate (APN-AMBR)";
    let expected = (short((72, 0), 4), "7.7.7", invalid);
    assert_eq!(found(32, "4800040000000001", ambr), expected);
    let expected = (short((72, 0), 0), "7.7.7", invalid);
    assert_eq!(found(32, "48000000", ambr), expected);
    // Its conditional Indication decodes with 1 octet, and has 2
    let expected = (short((77, 0), 1), "7.7.7", invalid);
    assert_eq!(found(32, "4d00010080", "/Indication Flags"), expected);
    // Its mandatory RAT Type is empty, and has 1 octet
    let null = DeviationKind::NullLength { ie: (82, 0) };
    assert_eq!(found(32, "52000000", "/RAT Type"), (null, "7.7.7", invalid));

    // The receiver ignores a Serving Network, which is conditional-optional
    let expected = (short((83, 0), 2), "7.7.7", None);
    assert_eq!(found(32, "5300020002f8", "/Serving Network"), expected);
    // Nobody answers a Create Session Response, here with an empty APN Restriction
    let expected = (short((127, 0), 0), "7.7.7", None);
    assert_eq!(
        found(33, "0200020010007f000000", "/APN Restriction"),
        expected
    );
}

/// §7.7.8: an IE that is long enough and has a wrong value is "Mandatory IE incorrect".
#[test]
fn an_ie_with_a_wrong_value_is_answered_with_mandatory_ie_incorrect() {
    let incorrect = Some(CauseValue::MandatoryIeIncorrect);
    // A Create Session Request whose Sender F-TEID, which has no fixed number of octets,
    // ends in its TEID
    let kind = DeviationKind::MandatoryIncorrect { ie: (87, 0) };
    let name = "/Sender F-TEID for Control Plane";
    assert_eq!(found(32, "570002008a00", name), (kind, "7.7.8", incorrect));
    // Its APN is empty
    let null = DeviationKind::NullLength { ie: (71, 0) };
    let name = "/Access Point Name (APN)";
    assert_eq!(found(32, "47000000", name), (null, "7.7.8", incorrect));
}
