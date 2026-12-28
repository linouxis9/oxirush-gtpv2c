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

//! The rules of `check()` that need more than the table of a message: which messages reject,
//! which IEs a rejection needs, spare bits of an IE header, and values that do not encode.

use oxirush_gtpv2c::*;

fn check(octets: &str) -> Vec<Deviation> {
    Message::decode(&hex::decode(octets).unwrap())
        .unwrap()
        .check()
}

fn kinds(found: Vec<Deviation>) -> Vec<DeviationKind> {
    found.into_iter().map(|deviation| deviation.kind).collect()
}

/// A Delete Bearer Request can have a Cause that rejects, such as "S1-U Path Failure" (Table
/// 8.4-1, NOTE 8). It is a request: its other IEs are not those of a rejection.
#[test]
fn an_initial_message_is_no_rejection() {
    let request = DeleteBearerRequest::default()
        .with_linked_eps_bearer_id(Ebi::new(5))
        .with_cause(CauseValue::S1uPathFailure);
    let found = Message::tunnel(1, 1, request).check();
    assert!(found.is_empty(), "{found:?}");
    // And its mandatory IEs are mandatory
    let restart = PgwRestartNotification::default().with_cause(CauseValue::S1uPathFailure);
    let found = kinds(Message::tunnel(1, 1, restart).check());
    let missing = |kind: &DeviationKind| matches!(kind, DeviationKind::MandatoryMissing { .. });
    assert_eq!(found.iter().filter(|kind| missing(kind)).count(), 2);
}

/// The rejection of a UE Registration Query has the IMSI too (§6.1.1).
#[test]
fn a_rejected_ue_registration_query_has_the_imsi() {
    let response = UeRegistrationQueryResponse::rejected(CauseValue::ImsiImeiNotKnown);
    let found = kinds(Message::tunnel(1, 1, response.clone()).check());
    assert_eq!(found, [DeviationKind::MandatoryMissing { ie: (1, 0) }]);
    let response = response.with_imsi(Imsi::new("208930000000001").unwrap());
    let found = Message::tunnel(1, 1, response).check();
    assert!(found.is_empty(), "{found:?}");
}

/// A Bearer Context whose Cause rejects needs no other IE (§6.1.1), and can have them.
#[test]
fn a_rejected_bearer_context_needs_only_its_cause() {
    let bearer = |cause: CauseValue| BearerContextModifiedInModifyBearerResponse {
        cause: Some(cause.into()),
        ..Default::default()
    };
    let check = |bearer| {
        let response = ModifyBearerResponse::new(CauseValue::RequestAcceptedPartially);
        let response = response.with_bearer_contexts_modified(bearer);
        kinds(Message::tunnel(1, 1, response).check())
    };
    let rejected = bearer(CauseValue::ContextNotFound);
    assert_eq!(check(rejected.clone()), []);
    assert_eq!(check(rejected.with_eps_bearer_id(Ebi::new(5))), []);
    let missing = DeviationKind::MandatoryMissing { ie: (73, 0) };
    assert_eq!(check(bearer(CauseValue::RequestAccepted)), [missing]);
}

/// A Cause that is about an IE names it (§8.4). "Invalid length" can be about the message.
#[test]
fn a_cause_about_an_ie_names_it() {
    let found = |cause: CauseValue| {
        let response = CreateSessionResponse::rejected(cause);
        Message::tunnel(1, 1, response).check().len()
    };
    assert_eq!(found(CauseValue::MandatoryIeMissing), 1);
    assert_eq!(found(CauseValue::MandatoryIeIncorrect), 1);
    assert_eq!(found(CauseValue::ConditionalIeMissing), 1);
    assert_eq!(found(CauseValue::InvalidLength), 0);
}

/// Only a Create Session Response and a Create Bearer Response can have the P flag (§5.5.1).
#[test]
fn the_p_flag_is_of_two_messages() {
    let found = |body: Body| {
        let mut message = Message::tunnel(1, 1, body);
        message.header.piggybacked = true;
        let found = message.check();
        found.iter().any(|deviation| deviation.path == "/header/P")
    };
    let cause = CauseValue::NoResourcesAvailable;
    assert!(!found(CreateSessionResponse::rejected(cause).into()));
    assert!(!found(CreateBearerResponse::rejected(cause).into()));
    assert!(found(DeleteSessionRequest::default().into()));
    assert!(found(EchoRequest::default().into()));
}

/// The receiver discards a message of another version, and gives it no Cause (§7.7.2).
#[test]
fn another_version_has_no_cause() {
    // Version 3 of a Create Session Request without IEs
    let found = check("682000080000000000000100");
    assert_eq!(
        found[0].to_string(),
        "invalid version: expected 2, found 3 (TS 29.274 7.7.2) at /header/Version"
    );
    assert!(found.iter().all(|deviation| deviation.answer().is_none()));
    // A GTPv1 Echo Request, whose header has other fields
    let octets = hex::decode("320100040000000000010000").unwrap();
    assert_eq!(Message::decode(&octets).unwrap_err().answer(), None);
}

/// A receiver applies the error handling "in decreasing priority" (§7.7.1): a missing IE
/// (§7.7.6) before an IE that is too short (§7.7.7) before a wrong value (§7.7.8).
#[test]
fn the_deviation_to_answer_comes_first() {
    // A Create Session Request with an empty RAT Type, an IMSI without digits, a Sender F-TEID
    // and one Bearer Context, but no APN
    let found = check(concat!(
        "482000420000000000000100",
        "52000000",
        "570009008a000000010a000001",
        "01000200ffff",
        "5d001f00",
        "4900010005",
        "5000160008",
        "09",
        "0000000000000000000000000000000000000000"
    ));
    let causes: Vec<_> = found.iter().map(|deviation| deviation.cause).collect();
    assert_eq!(
        causes,
        [
            Some(CauseValue::MandatoryIeMissing),
            Some(CauseValue::InvalidLength),
            Some(CauseValue::MandatoryIeIncorrect),
        ],
        "{found:#?}"
    );
}

/// The receiver does not evaluate the spare bits of octet 4 (§8.1): an IE that has them is
/// there.
#[test]
fn an_ie_with_spare_bits_is_not_missing() {
    // A Delete Bearer Failure Indication without its Bearer Context, whose Cause has a spare bit,
    // then without a Cause
    let missing = |octets: &str| -> Vec<(u16, u8)> {
        let missing = kinds(check(octets))
            .into_iter()
            .filter_map(|kind| match kind {
                DeviationKind::MandatoryMissing { ie } => Some(ie),
                _ => None,
            });
        missing.collect()
    };
    assert_eq!(
        missing(
            "4843000e00000001000001000200020010 00"
                .replace(' ', "")
                .as_str()
        ),
        [(93, 0)]
    );
    assert_eq!(
        missing(
            "4843000e000000010000010002000210 1000"
                .replace(' ', "")
                .as_str()
        ),
        [(93, 0)]
    );
    assert_eq!(missing("484300080000000100000100"), [(2, 0), (93, 0)]);
}

/// An IE with spare bits in its header has its value, in its field. The message encodes to the
/// same octets, also through its tree.
#[test]
fn an_ie_with_spare_bits_is_decoded() {
    // Echo Request with a Recovery whose octet 4 is 0x20
    let octets = hex::decode("40010009000001000300012005").unwrap();
    let message = Message::decode(&octets).unwrap();
    assert_eq!(
        message.body::<EchoRequest>().unwrap().recovery().unwrap(),
        5
    );
    assert_eq!(message.encode().unwrap(), octets);
    let found = message.check();
    assert_eq!(kinds(found), [DeviationKind::SpareBits]);
    #[cfg(feature = "tree")]
    {
        let again = Message::from_tree(&message.to_tree()).unwrap();
        assert_eq!(again.encode().unwrap(), octets);
    }
}

/// A UE Usage Type of no octets says that the subscriber has none (Table 7.3.9-1, NOTE 1).
#[test]
fn an_empty_ue_usage_type_is_a_value() {
    let request = ContextResponse::default().with_ue_usage_type(IntegerNumber::default());
    let octets = Message::tunnel(1, 1, request.clone()).encode().unwrap();
    let message = Message::decode(&octets).unwrap();
    let decoded = message.body::<ContextResponse>().unwrap();
    let expected = IntegerNumber { value: 0, size: 0 };
    assert_eq!(*decoded.ue_usage_type().unwrap(), expected);
    assert_eq!(*decoded, request);
}

/// `check()` reports each value that `encode()` refuses.
#[test]
fn a_value_that_does_not_encode_is_reported() {
    fn refused<'a, T: Codec<'a, P = Gtpv2c>>(value: T, field: &str) {
        let error = value.encode(&mut Vec::new()).unwrap_err().to_string();
        assert!(error.contains(field), "{error}");
        let found = value.deviations();
        let texts: Vec<String> = found.iter().map(ToString::to_string).collect();
        assert!(texts.iter().any(|text| text.contains(field)), "{texts:?}");
    }
    let address = std::net::Ipv4Addr::new(10, 45, 0, 2);
    let mut paa = Paa::ipv4(address);
    assert!(paa.deviations().is_empty());
    paa.pdn_type = PdnTypeValue::Ipv6;
    refused(paa, "PDN Address and Prefix");

    // The flags V4 and V6 of an F-TEID, and its addresses
    let teid = FTeid::ipv4(InterfaceType::S11MmeGtpC, 1, address);
    assert!(teid.deviations().is_empty());
    let without = |v4, v6| FTeid {
        v4,
        v6,
        ..teid.clone()
    };
    refused(without(false, false), "IPv4 address");
    refused(without(true, true), "IPv6 address");
    let no_address = FTeid {
        ipv4: None,
        ..teid.clone()
    };
    refused(no_address, "IPv4 address");

    let tac = Location::new(Plmn([0x02, 0xf8, 0x39]), 0x1_0000);
    refused(Uli::default().with(LocationKind::Tai, tac), "TAI");

    let csids = vec![1; 16];
    refused(
        FqCsid {
            csids,
            ..Default::default()
        },
        "Number of CSIDs",
    );

    type Context = MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'static>;
    assert!(Context::default().deviations().is_empty());
    let count = Context {
        nas_uplink_count: 1 << 24,
        ..Default::default()
    };
    refused(count, "NAS Uplink Count");
    refused(
        Context {
            ksi_asme: 8,
            ..Default::default()
        },
        "KSIASME",
    );
    let nh = Some(NextHop {
        ncc: 8,
        ..Default::default()
    });
    refused(
        Context {
            nh,
            ..Default::default()
        },
        "NCC",
    );

    let template = |operation: u8, filter: PacketFilter<'static>, count: usize| {
        EpsBearerLevelTrafficFlowTemplate {
            operation,
            filters: vec![filter; count],
            ..Default::default()
        }
    };
    let filter = PacketFilter {
        identifier: 1,
        direction: 3,
        spare: 0,
        filter: Some((16, Octets::from(&[0x30, 0x11]))),
    };
    assert!(template(1, filter.clone(), 1).deviations().is_empty());
    refused(template(1, filter.clone(), 16), "Number of packet filters");
    refused(template(5, filter.clone(), 1), "Packet filter direction");
    let empty = PacketFilter {
        filter: None,
        ..filter.clone()
    };
    refused(template(1, empty, 1), "Packet filter contents");
    let wide = PacketFilter {
        identifier: 16,
        ..filter
    };
    refused(template(1, wide, 1), "Packet filter identifier");
}

/// A ULI has one eNodeB ID at most (§8.21).
#[test]
fn a_uli_has_one_enodeb_id() {
    let location = Location::new(Plmn([0x02, 0xf8, 0x39]), 1);
    let uli = Uli::default().with(LocationKind::MacroEnodeB, location);
    assert!(uli.deviations().is_empty());
    let uli = uli.with(LocationKind::ExtendedMacroEnodeB, location);
    let found = uli.deviations();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].clause, "8.21");
}

/// The constructors of a PAA: the IPv6 prefix has 64 bits (§8.14).
#[test]
fn a_paa_by_its_addresses() {
    let (v4, v6) = ("10.45.0.2".parse().unwrap(), "2001:db8::1".parse().unwrap());
    let encoded = |paa: Paa| {
        let mut octets = Vec::new();
        paa.encode(&mut octets).unwrap();
        assert!(paa.deviations().is_empty());
        hex::encode(octets)
    };
    assert_eq!(encoded(Paa::ipv4(v4)), "010a2d0002");
    assert_eq!(
        encoded(Paa::ipv6(v6)),
        "024020010db8000000000000000000000001"
    );
    assert_eq!(
        encoded(Paa::dual(v4, v6)),
        "034020010db80000000000000000000000010a2d0002"
    );
}

/// `Debug` prints no octet of an unknown message, nor of an unknown IE: both can have keys,
/// as those of TS 29.280 have.
#[test]
fn the_debug_of_an_unknown_message_hides_its_octets() {
    let octets = hex::decode("48190010000000010000010036000400a5a5a5a5").unwrap();
    let message = Message::decode(&octets).unwrap();
    let text = format!("{message:?}");
    assert!(text.contains("Other(25, 8 octets)"), "{text}");
    let ie = format!("{:?}", RawIe::new(54, 0, &octets[16..]));
    assert!(ie.contains("4 octets") && !ie.contains("165"), "{ie}");
}

/// A message full of short, empty or unexpected IEs: `check()` gives each one its path. The
/// time grows with their number, not with its square, which would be minutes here.
#[test]
fn a_message_full_of_wrong_ies_is_checked() {
    let shapes = [
        ("an empty RAT Type", "52000000"),
        ("an AMBR of 1 octet", "4800010000"),
        ("an unknown type", "f9000000"),
        ("spare bits", "5200010006"),
        ("an instance of no row", "5200010106"),
        ("a Private Extension", "ff000200000a"),
    ];
    for (what, ie) in shapes {
        let ie = hex::decode(ie).unwrap();
        let count = 65_000 / ie.len();
        let mut octets = vec![0x48, 32, 0, 0, 0, 0, 0, 1, 0, 0, 1, 0];
        octets.extend(ie.repeat(count));
        let length = u16::try_from(octets.len() - 4).unwrap();
        octets[2..4].copy_from_slice(&length.to_be_bytes());
        let found = Message::decode(&octets).unwrap().check();
        if what != "a Private Extension" {
            assert!(found.len() >= count, "{what}: {}", found.len());
        }
    }
}

#[test]
fn a_rejected_ue_registration_query_needs_imsi_instance_zero() {
    let missing = DeviationKind::MandatoryMissing { ie: (1, 0) };
    // Empty IMSI, first in the wrong instance, then in the expected instance.
    let wrong = kinds(check("489f0012000000010000010002000200600001000001"));
    assert!(wrong.contains(&missing), "{wrong:?}");
    assert!(wrong.contains(&DeviationKind::Unexpected { ie: (1, 1) }));
    let empty = kinds(check("489f0012000000010000010002000200600001000000"));
    assert!(!empty.contains(&missing), "{empty:?}");
    assert!(empty.contains(&DeviationKind::NullLength { ie: (1, 0) }));
}

/// TS 24.008 §10.5.6.12 allows 257 octets including the IEI and length.
#[test]
fn a_tft_or_tad_has_at_most_255_value_octets() {
    fn check_template<'a>(value: impl Codec<'a, P = Gtpv2c>, octets: &[u8], clause: &str) {
        let mut encoded = Vec::new();
        value.encode(&mut encoded).unwrap();
        assert_eq!(encoded, octets);
        let found = value.deviations();
        if octets.len() == 255 {
            assert!(found.is_empty(), "{found:?}");
        } else {
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].clause, clause);
        }
    }
    for length in [252, 253] {
        // No TFT operation, one parameter with an eight-bit length.
        let mut octets = vec![0xd0, 1, length];
        octets.resize(3 + usize::from(length), 0);
        let tft = EpsBearerLevelTrafficFlowTemplate::decode(&octets).unwrap();
        check_template(tft, &octets, "8.19");
        check_template(Tad::decode(&octets).unwrap(), &octets, "8.20");
    }
}

/// Octets after the packet filters do not fit the number of packet filters, which is a
/// syntactical error (TS 24.301, 6.4.2.4).
#[test]
fn octets_after_the_packet_filters_are_reported() {
    // Create a TFT with one packet filter, whose content is a protocol identifier
    let mut octets = hex::decode("213108023006").unwrap();
    let found = |octets: &[u8]| Tad::decode(octets).unwrap().deviations();
    assert!(found(&octets).is_empty());
    octets.push(0);
    let [extra] = &found(&octets)[..] else {
        panic!("{:?}", found(&octets))
    };
    assert_eq!(extra.clause, "8.20");
    assert!(matches!(extra.kind, DeviationKind::Rule(_)));
    // The receiver ignores all of an IE with the operation 0
    assert!(found(&[0, 1]).is_empty());
}

#[test]
fn paa_distinguishes_dynamic_and_assigned_ipv6_prefixes() {
    // Table 7.2.1-1 uses all zeroes for a dynamic address request. §8.14 uses /64
    // for an assigned address.
    for kind in [2, 3] {
        for (prefix, interface, valid) in
            [(0, 0, true), (0, 1, false), (64, 1, true), (56, 1, false)]
        {
            let mut wire = vec![0; if kind == 2 { 18 } else { 22 }];
            wire[0] = kind;
            wire[1] = prefix;
            wire[17] = interface;
            let paa = Paa::decode(&wire).unwrap();
            let found = paa.deviations();
            assert_eq!(found.is_empty(), valid);
            let mut encoded = Vec::new();
            paa.encode(&mut encoded).unwrap();
            assert_eq!(encoded, wire);
        }
    }
}

/// A request for a dynamic address has an IPv6 Prefix Length of 0 (Table 7.2.1-1).
#[test]
fn a_dynamic_ipv6_address_is_requested_with_a_zero_prefix_length() {
    use std::net::{Ipv4Addr, Ipv6Addr};
    let any = Ipv6Addr::UNSPECIFIED;
    for paa in [Paa::ipv6(any), Paa::dual(Ipv4Addr::UNSPECIFIED, any)] {
        assert_eq!(paa.ipv6, Some((0, any)));
        assert!(session_deviations(session_request().with_pdn_address_allocation(paa)).is_empty());
    }
    let wrong = Paa {
        ipv6: Some((64, any)),
        ..Paa::ipv6(any)
    };
    let found = session_deviations(session_request().with_pdn_address_allocation(wrong));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].clause, "Table 7.2.1-1");
    assert_eq!(found[0].path, "/gtpv2c/PDN Address Allocation (PAA)");
}

#[test]
fn non_ip_and_ethernet_have_no_address_octets() {
    for kind in [4, 5] {
        assert!(Paa::decode(&[kind]).unwrap().deviations().is_empty());
        let wire = [kind, 1, 2, 3, 4];
        let paa = Paa::decode(&wire).unwrap();
        let found = paa.deviations();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].clause, "8.14");
        assert!(matches!(found[0].kind, DeviationKind::Rule(_)));
        let mut encoded = Vec::new();
        paa.encode(&mut encoded).unwrap();
        assert_eq!(encoded, wire);
    }
}

#[test]
fn an_assigned_ipv6_address_has_a_nonzero_interface_identifier() {
    for address in ["2001:db8::", "2001:db8::1"] {
        let address: std::net::Ipv6Addr = address.parse().unwrap();
        let accepted = CauseValue::RequestAccepted;
        let bearer = BearerContextCreatedInCreateSessionResponse::new(5, accepted);
        let response = CreateSessionResponse::new(accepted, [bearer])
            .with_pdn_address_allocation(Paa::ipv6(address));
        let found = Message::tunnel(11, 1, response).check();
        if address.octets()[15] == 0 {
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].clause, "Table 7.2.2-1");
            assert_eq!(found[0].path, "/gtpv2c/PDN Address Allocation (PAA)");
            assert!(matches!(found[0].kind, DeviationKind::Rule(_)));
            assert_eq!(found[0].answer(), None);
            assert_eq!(found[0].offending_ie(), None);
        } else {
            assert!(found.is_empty());
        }
    }
}

fn session_request() -> CreateSessionRequest<'static> {
    let mme = FTeid::ipv4(InterfaceType::S11MmeGtpC, 1, [192, 0, 2, 1].into());
    let bearer = BearerContextToBeCreatedInCreateSessionRequest::new(
        5,
        BearerLevelQualityOfService::new(9).with_priority_level(8),
    );
    CreateSessionRequest::new(
        RatTypeValue::Eutran,
        mme,
        Apn::new("internet.mnc093.mcc208.gprs").unwrap(),
        [bearer],
    )
}

fn session_deviations(request: CreateSessionRequest<'_>) -> Vec<Deviation> {
    let message = Message::tunnel(0, 1, request);
    let wire = message.encode().unwrap();
    let decoded = Message::decode(&wire).unwrap();
    assert_eq!(decoded.encode().unwrap(), wire);
    let found = message.check();
    assert_eq!(decoded.check(), found);
    #[cfg(feature = "tree")]
    for d in found.iter().filter(|d| d.clause == "Table 7.2.1-1") {
        assert_eq!(paths::select(&decoded.to_tree(), &d.path).unwrap().len(), 1);
    }
    found
}

#[test]
fn a_create_session_request_uses_the_same_pdn_type_in_both_ies() {
    use PdnTypeValue::*;
    // Include dynamic requests for all three IP forms and both addressless forms.
    let kinds = [
        (Ipv4, 5),
        (Ipv6, 18),
        (Ipv4v6, 22),
        (NonIp, 1),
        (Ethernet, 1),
    ];
    for (kind, length) in kinds {
        let mut wire = vec![0; length];
        wire[0] = kind.value();
        let paa = Paa::decode(&wire).unwrap();
        let request = session_request().with_pdn_address_allocation(paa);
        assert!(session_deviations(request.clone()).is_empty());
        for (separate, _) in kinds {
            let found = session_deviations(request.clone().with_pdn_type(separate));
            if separate == kind {
                assert!(found.is_empty(), "{found:?}");
            } else {
                let [mismatch] = &found[..] else {
                    panic!("PDN type {separate:?}, PAA {kind:?}: {found:?}")
                };
                assert_eq!(mismatch.clause, "Table 7.2.1-1");
                assert_eq!(mismatch.path, "/gtpv2c/PDN Type");
                assert!(matches!(mismatch.kind, DeviationKind::Rule(_)));
                // Note 1 permits the receiver to ignore the redundant field.
                assert_eq!(mismatch.answer(), None);
                assert_eq!(mismatch.offending_ie(), None);
            }
        }
    }
}

#[test]
fn the_pdn_type_check_leaves_optional_fields_and_partial_assignments_alone() {
    use std::net::{Ipv4Addr, Ipv6Addr};
    assert!(session_deviations(session_request()).is_empty());
    let request = session_request().with_pdn_type(PdnTypeValue::Ipv4v6);
    assert!(session_deviations(request.clone()).is_empty());
    let static_v4 = Paa {
        pdn_type: PdnTypeValue::Ipv4v6,
        ipv6: Some((0, Ipv6Addr::UNSPECIFIED)),
        ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)),
        ..Paa::default()
    };
    let static_v6 = Paa::dual(Ipv4Addr::UNSPECIFIED, "2001:db8::1".parse().unwrap());
    for paa in [static_v4, static_v6] {
        assert!(session_deviations(request.clone().with_pdn_address_allocation(paa)).is_empty());
    }
}

#[test]
fn a_reserved_pdn_type_has_its_own_diagnostic() {
    let request = session_request()
        .with_pdn_type(PdnTypeValue::Ipv4)
        .with_pdn_address_allocation(Paa::decode(&[6]).unwrap());
    let found = session_deviations(request);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, DeviationKind::ReservedValue { value: 6 });
    assert_eq!(found[0].clause, "8.14");
}

#[test]
fn the_pdn_type_check_uses_only_the_first_occurrence() {
    // The later type must neither introduce nor hide a disagreement (§7.7.10).
    for (first, later, mismatch) in [
        (PdnTypeValue::Ipv4, 2, false),
        (PdnTypeValue::Ipv6, 1, true),
    ] {
        let mut request = session_request()
            .with_pdn_type(first)
            .with_pdn_address_allocation(Paa::ipv4(std::net::Ipv4Addr::UNSPECIFIED));
        request.raw.push(RawIe::new(99, 0, [later]));
        let found = session_deviations(request);
        assert!(
            found
                .iter()
                .any(|d| d.kind == DeviationKind::Repeated { ie: (99, 0) })
        );
        assert_eq!(
            found
                .iter()
                .any(|d| matches!(d.kind, DeviationKind::Rule(_))),
            mismatch
        );
    }
}

#[test]
fn the_s2a_and_s2b_senders_omit_the_redundant_pdn_type() {
    for interface in [InterfaceType::S2aTwanGtpC, InterfaceType::S2bEpdgGtpC] {
        let sender = FTeid::ipv4(interface, 1, [192, 0, 2, 1].into());
        let request = session_request()
            .with_sender_f_teid_for_control_plane(sender)
            .with_rat_type(RatTypeValue::Wlan)
            .with_pdn_address_allocation(Paa::ipv4(std::net::Ipv4Addr::UNSPECIFIED));
        assert!(session_deviations(request.clone()).is_empty());
        for kind in [PdnTypeValue::Ipv4, PdnTypeValue::Ipv6] {
            let found = session_deviations(request.clone().with_pdn_type(kind));
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].kind, DeviationKind::Excluded { ie: (99, 0) });
            assert_eq!(found[0].clause, "Table 7.2.1-1");
            assert_eq!(found[0].answer(), None);
        }
    }
}
