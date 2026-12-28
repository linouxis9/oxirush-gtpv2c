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

//! A first message of each kind: the Echo Request and its response, a Create Session
//! Request with a Bearer Context, an IE of an instance that its table does not have, and
//! one with its spare bits set, each byte-exact through its tree.

use oxirush_gtpv2c::*;
#[cfg(feature = "tree")]
use oxirush_gtpv2c::{table::ie_type_info, tree};

fn round_trip(octets: &[u8]) -> Message<'_> {
    let message = Message::decode(octets).expect("a message");
    assert_eq!(message.encode().unwrap(), octets, "the octets of {message}");
    #[cfg(feature = "tree")]
    {
        let tree = message.to_tree();
        let again = Message::from_tree(&tree).unwrap_or_else(|error| panic!("{error}: {tree}"));
        assert_eq!(again, message, "{tree}");
        assert_eq!(again.encode().unwrap(), octets, "the octets of {tree}");
    }
    message
}

#[test]
fn echo_request_and_response() {
    // Echo Request: Recovery 5
    let request = round_trip(&[
        0x40, 0x01, 0x00, 0x09, 0x00, 0x00, 0x01, 0x00, 0x03, 0x00, 0x01, 0x00, 0x05,
    ]);
    assert!(request.check().is_empty(), "{:?}", request.check());
    let Body::EchoRequest(echo) = &request.body else {
        panic!("{request}")
    };
    assert_eq!(
        echo.recovery.as_ref().map(|recovery| recovery.value),
        Some(5)
    );
    // Echo Response: Recovery 9
    let response = round_trip(&[
        0x40, 0x02, 0x00, 0x09, 0x00, 0x00, 0x01, 0x00, 0x03, 0x00, 0x01, 0x00, 0x09,
    ]);
    assert!(response.check().is_empty(), "{:?}", response.check());
}

#[cfg(feature = "tree")]
#[test]
fn parsed_and_text_paths_read_and_edit_the_same_ie() {
    fn check(path: &(impl tree::AsPath + ?Sized)) {
        let mut message = Message::path(1, EchoRequest::new(5)).to_tree();
        let original = message.clone();
        assert_eq!(paths::select(&message, path).unwrap(), [&tree!(5)]);
        paths::set(&mut message, path, 6).unwrap();
        assert_eq!(paths::select(&message, path).unwrap(), [&tree!(6)]);
        paths::remove(&mut message, path).unwrap();
        assert!(paths::select(&message, path).unwrap().is_empty());
        let (row, info) = paths::row_at(&message, path).unwrap().unwrap();
        assert_eq!((row.name, info.ie_type), ("Recovery", 3));
        let absent = message.clone();
        let error = paths::remove(&mut message, path).unwrap_err();
        assert_eq!(error.kind(), tree::ErrorKind::NothingSelected);
        assert_eq!(message, absent);
        paths::set(&mut message, path, 5).unwrap();
        assert_eq!(message, original);
    }

    let text = String::from("/gtpv2c/Recovery");
    check(text.as_str());
    check(&text);
    check(&tree::Path::new(&text).unwrap());
}

#[cfg(feature = "tree")]
#[test]
fn a_malformed_path_leaves_the_message_unchanged() {
    let mut message = Message::path(1, EchoRequest::new(5)).to_tree();
    let original = message.clone();
    for path in ["gtpv2c/Recovery", "/gtpv2c/~2"] {
        let error = tree::Path::new(path).unwrap_err();
        assert_eq!(error.kind(), tree::ErrorKind::Path);
        assert_eq!(paths::select(&message, path).unwrap_err(), error);
        assert!(matches!(paths::row_at(&message, path), Err(e) if e == error));
        assert_eq!(paths::set(&mut message, path, 6).unwrap_err(), error);
        assert_eq!(paths::remove(&mut message, path).unwrap_err(), error);
        assert_eq!(message, original);
    }
}

#[test]
fn echo_request_without_recovery() {
    let request = round_trip(&[0x40, 0x01, 0x00, 0x04, 0x00, 0x00, 0x01, 0x00]);
    let found = request.check();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].kind,
        DeviationKind::MandatoryMissing { ie: (3, 0) }
    );
    assert_eq!(found[0].clause, "7.7.6");
    // An Echo Request is not answered with a Cause (§7.1.1)
    assert_eq!(found[0].cause, None);
}

#[test]
fn an_instance_of_no_row_and_spare_bits_are_kept() {
    // Echo Request: Recovery 5, one whose spare bits are set, and a Recovery of instance 1
    let octets = [
        0x40, 0x01, 0x00, 0x13, 0x00, 0x00, 0x01, 0x00, //
        0x03, 0x00, 0x01, 0x00, 0x05, //
        0x03, 0x00, 0x01, 0x10, 0x07, //
        0x03, 0x00, 0x01, 0x01, 0x06,
    ];
    let message = round_trip(&octets);
    let Body::EchoRequest(echo) = &message.body else {
        panic!("{message}")
    };
    assert_eq!(echo.raw.len(), 2);
    // The second one repeats the first, as the spare bits do not count
    let kept: Vec<_> = echo.raw.iter().map(|ie| (ie.instance, ie.spare)).collect();
    assert_eq!(kept, [(0, 1), (1, 0)]);
    let found = message.check();
    let kinds: Vec<_> = found
        .iter()
        .map(|deviation| (deviation.clause, deviation.kind.clone()))
        .collect();
    assert!(
        kinds.contains(&("7.7.9", DeviationKind::Unexpected { ie: (3, 1) })),
        "{found:?}"
    );
    assert!(
        kinds.contains(&("8.2.1", DeviationKind::SpareBits)),
        "{found:?}"
    );
}

#[test]
fn a_create_session_request() {
    // Header with TEID 0, sequence 0x10; IMSI, RAT Type E-UTRAN, Sender F-TEID, APN,
    // and a Bearer Context to be created of an EBI 5 and a Bearer QoS
    let mut ies = Vec::new();
    let ie = |ies: &mut Vec<u8>, ie_type: u8, instance: u8, value: &[u8]| {
        ies.push(ie_type);
        ies.extend_from_slice(&(value.len() as u16).to_be_bytes());
        ies.push(instance);
        ies.extend_from_slice(value);
    };
    ie(
        &mut ies,
        1,
        0,
        &[0x02, 0x08, 0x93, 0x00, 0x00, 0x00, 0x00, 0xf1],
    );
    ie(&mut ies, 82, 0, &[6]);
    ie(
        &mut ies,
        87,
        0,
        &[0x8a, 0x00, 0x00, 0x00, 0x01, 127, 0, 0, 1],
    );
    ie(&mut ies, 71, 0, b"\x08internet\x06mnc093\x06mcc208\x04gprs");
    let mut bearer = Vec::new();
    ie(&mut bearer, 73, 0, &[5]);
    ie(
        &mut bearer,
        80,
        0,
        &[
            0x09, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
    );
    ie(&mut ies, 93, 0, &bearer);
    let mut octets = vec![0x48, 32];
    octets.extend_from_slice(&((8 + ies.len()) as u16).to_be_bytes());
    octets.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0x10, 0]);
    octets.extend_from_slice(&ies);
    let message = round_trip(&octets);
    let Body::CreateSessionRequest(request) = &message.body else {
        panic!("{message}")
    };
    assert_eq!(request.bearer_contexts_to_be_created.len(), 1);
    assert!(
        request.bearer_contexts_to_be_created[0]
            .eps_bearer_id
            .is_some()
    );
    let found = message.check();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_rejection_names_its_offending_ie() {
    // Create Session Response: Cause "Mandatory IE missing", of the RAT Type (82, instance 0)
    let octets = [
        0x48, 33, 0x00, 0x12, 0x00, 0x00, 0x10, 0x01, 0x00, 0x00, 0x02, 0x00, //
        0x02, 0x00, 0x06, 0x00, 70, 0x00, 82, 0x00, 0x00, 0x00,
    ];
    let message = round_trip(&octets);
    let Body::CreateSessionResponse(response) = &message.body else {
        panic!("{message}")
    };
    let cause = response.cause.as_ref().unwrap();
    assert_eq!(cause.value, CauseValue::MandatoryIeMissing);
    assert_eq!(
        cause.offending_ie.map(|ie| (ie.ie_type, ie.instance)),
        Some((82, 0))
    );
    assert!(message.check().is_empty(), "{:?}", message.check());
    #[cfg(feature = "tree")]
    assert_eq!(
        message.to_tree()["ies"]["Cause"].to_string(),
        r#"{"Cause value":"Mandatory IE missing","Offending IE":{"Type":82,"Instance":0}}"#
    );
}

#[test]
fn ies_kept_as_octets_keep_their_order_through_a_tree() {
    // Delete Bearer Command: a Bearer Context of instance 15 with its spare bits set, of
    // no row, then one of the row whose content does not frame, both kept as octets
    let octets = hex::decode(
        "4842002e11223644000001005d000fffffffffffffffff01000a5c000100025d000f0049000100065c000100005d000f0049",
    )
    .unwrap();
    #[cfg_attr(not(feature = "tree"), allow(unused_variables))]
    let message = round_trip(&octets);
    #[cfg(feature = "tree")]
    {
        let read = Message::from_tree(&message.to_tree()).unwrap();
        assert_eq!(read.check(), message.check());
    }
}

#[cfg(feature = "tree")]
#[test]
fn the_conditions_that_a_message_shows() {
    let kinds = |tree: tree::Value| -> Vec<(String, &'static str, DeviationKind)> {
        let found = Message::from_tree(&tree).unwrap().check();
        found
            .into_iter()
            .map(|d| (d.path, d.clause, d.kind))
            .collect()
    };
    // An accepting Forward Relocation Response has the target's Sender F-TEID (7.3.2-1)
    let response = tree!({
        "message": "Forward Relocation Response",
        "header": {"TEID": 1, "Sequence Number": 1},
        "ies": {"Cause": {"Cause value": "Request accepted"}}
    });
    assert_eq!(
        kinds(response),
        [(
            "/gtpv2c/Sender's F-TEID for Control Plane".to_string(),
            "7.7.6",
            DeviationKind::ConditionalMissing { ie: (87, 0) }
        )]
    );
    // A PGW Back-Off Time of a Create Session Response that is no rejection for "APN
    // Congestion", and an Indication of no flag set (7.2.2-1)
    let response = tree!({
        "message": "Create Session Response",
        "header": {"TEID": 1, "Sequence Number": 1},
        "ies": {
            "Cause": {"Cause value": "Request accepted"},
            "Indication Flags": {},
            "Bearer Contexts created": [{"EPS Bearer ID": 5, "Cause": {"Cause value": "Request accepted"}}],
            "PGW Back-Off Time": {"Timer unit": 1, "Timer value": 3}
        }
    });
    let found = kinds(response);
    let excluded: Vec<&str> = found
        .iter()
        .filter(|(_, _, kind)| matches!(kind, DeviationKind::Excluded { .. }))
        .map(|(path, ..)| &path[..])
        .collect();
    assert_eq!(
        excluded,
        ["/gtpv2c/PGW Back-Off Time", "/gtpv2c/Indication Flags"],
        "{found:?}"
    );
}

#[test]
fn a_bearer_tft_by_its_packet_filters() {
    // Create new TFT, one bidirectional packet filter of precedence 16: a protocol
    // identifier 17 (UDP) and a single remote port 2152, then a parameter
    let octets = [
        0x31, 0x31, 0x10, 0x05, 0x30, 0x11, 0x50, 0x08, 0x68, 0x02, 0x01, 0x05,
    ];
    let tft = EpsBearerLevelTrafficFlowTemplate::decode(&octets).unwrap();
    assert_eq!((tft.operation, tft.filters.len()), (1, 1));
    let filter = &tft.filters[0];
    assert_eq!(
        (filter.identifier, filter.direction, filter.spare),
        (1, 3, 0)
    );
    assert_eq!(tft.parameters.as_ref().map(|p| p[0].identifier), Some(2));
    let mut again = Vec::new();
    tft.encode(&mut again).unwrap();
    assert_eq!(again, octets);
    assert!(tft.deviations().is_empty());
    #[cfg(feature = "tree")]
    assert_eq!(
        ie_type_info(84)
            .unwrap()
            .tree_of(&octets, None)
            .unwrap()
            .to_string(),
        r#"{"TFT operation code":1,"Packet filters":[{"Packet filter identifier":1,"Packet filter direction":3,"Packet filter evaluation precedence":16,"Packet filter contents":"3011500868"}],"Parameters":[{"Parameter identifier":2,"Parameter contents":"05"}]}"#
    );
}

/// The receiver ignores a TFT of operation 0, and 7 is reserved (TS 24.008 Table 10.5.162).
#[test]
fn the_operation_of_a_tft() {
    let found = |octets: &[u8]| -> Vec<DeviationKind> {
        let tft = EpsBearerLevelTrafficFlowTemplate::decode(octets).unwrap();
        tft.deviations().into_iter().map(|d| d.kind).collect()
    };
    assert_eq!(found(&[0x00]), []);
    assert_eq!(found(&[0x01, 0x31, 0x10, 0x01, 0x30]), []);
    assert_eq!(found(&[0xe0]), [DeviationKind::ReservedValue { value: 7 }]);
}

/// An identifier has 2 spare bits beside the direction, and 4 without it.
#[cfg(feature = "tree")]
#[test]
fn the_spare_bits_of_a_packet_filter_in_a_tree() {
    use oxirush_gtpv2c::tree::{Value, from_value};
    let read = |operation: u8, filter: Value| {
        let tree = tree!({"TFT operation code": operation, "Packet filters": [filter]});
        let tft = from_value::<EpsBearerLevelTrafficFlowTemplate>(&tree)?;
        let mut octets = Vec::new();
        tft.encode(&mut octets).unwrap();
        Ok::<u8, tree::Error>(octets[1])
    };
    let create = |spare: u8| tree!({"Packet filter identifier": 1, "Spare": spare, "Packet filter evaluation precedence": 1});
    assert_eq!(read(1, create(3)).unwrap(), 0xc1);
    assert!(read(1, create(4)).is_err());
    assert_eq!(
        read(5, tree!({"Packet filter identifier": 1, "Spare": 15})).unwrap(),
        0xf1
    );
    assert!(
        read(
            5,
            tree!({"Packet filter identifier": 1, "Packet filter direction": 1})
        )
        .is_err()
    );
}

/// Only a header with a TEID has a message priority (§5.5.1).
#[test]
fn a_message_priority_needs_a_teid() {
    let mut echo = Message::path(1, EchoRequest::new(Recovery::new(5)));
    echo.header.priority = Some(3);
    let found = echo.check();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].path, "/header/Message Priority");
    assert_eq!(
        echo.encode().unwrap_err().to_string(),
        "invalid header: Message Priority does not match its flags or other fields (TS 29.274 5.5.1)"
    );
}

/// The number of digits of an identity (§8.3, §8.10, §8.11).
#[test]
fn an_identity_has_its_number_of_digits() {
    let imsi = Imsi::new("208930000000001").unwrap();
    assert_eq!(imsi.text().as_deref(), Some("208930000000001"));
    assert!(Imsi::new("1").is_ok());
    for wrong in ["", "2089300000000001", "20893000000000a"] {
        assert!(Imsi::new(wrong).is_err(), "{wrong}");
    }
    assert_eq!(
        Imsi::new("20893A").unwrap_err().to_string(),
        "invalid IMSI: expected 1 to 15 digits, found \"20893A\""
    );
    assert!(Mei::new("123456789012345").is_ok() && Mei::new("1234567890123456").is_ok());
    assert!(Mei::new("123").is_err());
    assert!(Msisdn::new(&"3".repeat(20)).is_ok() && Msisdn::new("").is_err());
}

#[test]
fn two_rows_of_one_key_are_one_field() {
    // Update Bearer Response: Cause, then an IP Address of instance 0, which is the
    // MME/S4-SGSN Identifier or the UE Local IP Address (Table 7.2.16-1, NOTE 2)
    let octets = hex::decode("4862001611223344000001000200020010004a000400c0a80001").unwrap();
    let message = round_trip(&octets);
    let Body::UpdateBearerResponse(response) = &message.body else {
        panic!("{message}")
    };
    assert_eq!(response.ip_address.len(), 1);
    // Its Bearer Contexts are left out
    let found = message.check();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].kind,
        DeviationKind::MandatoryMissing { ie: (93, 0) }
    );
}

#[test]
fn a_cause_of_fewer_octets_than_an_offending_ie_encodes_back() {
    // Create Bearer Response: a Bearer Context whose Cause has one octet after its flags,
    // fewer than an offending IE, which a later release may write (found by fuzzing)
    let octets = hex::decode(
        "4823004611223344000001000200020010005d00180002000300100049310000055700090081ffffffff010101035d00180004000200100049000104065700090081ffffffff01010103",
    )
    .unwrap();
    round_trip(&octets);
}

#[test]
fn new_takes_a_mandatory_list_as_its_values() {
    // A Create Session Request of two bearers to be created, given together
    let bearer = |ebi| {
        BearerContextToBeCreatedInCreateSessionRequest::new(
            Ebi::new(ebi),
            BearerLevelQualityOfService::new(9).with_priority_level(8),
        )
    };
    let request = CreateSessionRequest::new(
        RatType::new(RatTypeValue::Eutran),
        FTeid::ipv4(InterfaceType::S11MmeGtpC, 0, [10, 0, 0, 1].into()),
        Apn::new("internet.mnc093.mcc208.gprs").unwrap(),
        [bearer(5), bearer(6)],
    );
    assert_eq!(request.bearer_contexts_to_be_created.len(), 2);
    let octets = Message::tunnel(0, 1, request).encode().unwrap();
    round_trip(&octets);
}

#[test]
fn a_mandatory_ie_of_a_received_message_is_required_by_name() {
    // A Create Session Request of all its mandatory IEs, then the same without its RAT Type
    let bearer = BearerContextToBeCreatedInCreateSessionRequest::new(
        Ebi::new(5),
        BearerLevelQualityOfService::new(9).with_priority_level(8),
    );
    let mme = FTeid::ipv4(InterfaceType::S11MmeGtpC, 1, [10, 0, 0, 1].into());
    let mut request = CreateSessionRequest::new(
        RatType::new(RatTypeValue::Eutran),
        mme,
        Apn::new("internet.mnc093.mcc208.gprs").unwrap(),
        [bearer],
    );
    assert_eq!(request.rat_type(), Ok(RatTypeValue::Eutran));
    assert_eq!(
        request.bearer_contexts_to_be_created().map(<[_]>::len),
        Ok(1)
    );
    request.clear_rat_type();
    let missing = request.rat_type().unwrap_err();
    assert_eq!(
        missing.to_string(),
        "missing mandatory RAT Type in Create Session Request (Table 7.2.1-1)"
    );
    let error: Error = missing.into();
    assert_eq!(
        error.to_string(),
        "missing mandatory RAT Type in Create Session Request (Table 7.2.1-1)"
    );
}

#[test]
fn the_cause_and_the_recovery_are_read_of_any_message() {
    let echo = Message::path(1, EchoRequest::new(Recovery::new(5)));
    assert_eq!((echo.cause(), echo.recovery()), (None, Some(5)));
    let rejected = Message::tunnel(
        7,
        2,
        CreateSessionResponse::rejected(CauseValue::MandatoryIeMissing),
    );
    assert_eq!(
        (rejected.cause(), rejected.recovery()),
        (Some(CauseValue::MandatoryIeMissing), None)
    );
}

#[test]
fn the_ies_of_a_received_message_are_read_by_their_rows() -> Result<(), Error> {
    let bearer = BearerContextToBeCreatedInCreateSessionRequest::new(
        Ebi::new(5),
        BearerLevelQualityOfService::new(9).with_priority_level(8),
    );
    let mme = FTeid::ipv4(InterfaceType::S11MmeGtpC, 1, [10, 0, 0, 1].into());
    let request = CreateSessionRequest::new(
        RatType::new(RatTypeValue::Eutran),
        mme,
        Apn::new("internet.mnc093.mcc208.gprs")?,
        [bearer],
    );
    let message = Message::tunnel(0, 2, request);

    // The message of its type, or an error that names both
    let request = message.body::<CreateSessionRequest>()?;
    let echo = Message::path(1, EchoRequest::new(Recovery::new(5)));
    let wrong = echo.body::<CreateSessionRequest>().unwrap_err();
    let named = "expected Create Session Request, found Echo Request";
    assert_eq!(wrong.to_string(), named);
    assert_eq!(Error::from(wrong).to_string(), named);

    // An IE of one field gives its value, of an instance row too; another IE, itself
    assert_eq!(echo.body::<EchoRequest>()?.recovery()?, 5);
    assert_eq!(request.rat_type()?, RatTypeValue::Eutran);
    let sender = request.sender_f_teid_for_control_plane()?;
    assert_eq!(
        (sender.interface_type, sender.teid),
        (InterfaceType::S11MmeGtpC, 1)
    );
    assert_eq!(
        request.bearer_contexts_to_be_created()?[0].eps_bearer_id()?,
        5
    );

    // A conditional IE that the reader requires: the same error, without "mandatory"
    assert!(request.imsi.is_none());
    let missing = request.imsi().unwrap_err().to_string();
    assert_eq!(
        missing,
        "missing IMSI in Create Session Request (Table 7.2.1-1)"
    );
    Ok(())
}

/// A Delete Session Response with two Causes: `clear_cause()` and `set_cause()` leave none
/// that the next receiver could read.
#[test]
fn no_second_cause_stays_after_an_edit() {
    let octets = [
        0x48, 0x25, 0x00, 0x14, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, //
        0x02, 0x00, 0x02, 0x00, 0x10, 0x00, // Request accepted
        0x02, 0x00, 0x02, 0x00, 0x40, 0x00, // Context not found
    ];
    let mut message = round_trip(&octets).into_owned();
    let response = message.body_mut::<DeleteSessionResponse>().unwrap();
    assert_eq!(response.raw.len(), 1);
    let cause = response.cause.clone().unwrap();
    response.clear_cause();
    assert_eq!(message.encode().unwrap().len(), 12);

    let mut message = round_trip(&octets).into_owned();
    let response = message.body_mut::<DeleteSessionResponse>().unwrap();
    response.set_cause(cause);
    assert_eq!(message.encode().unwrap()[12..], octets[12..18]);
}

/// A message full of empty IEs of an unknown type: `check()` gives each one its path. The
/// time grows with their number, not with its square.
#[test]
fn a_message_full_of_unknown_ies_is_checked() {
    const IES: usize = 16_000;
    let mut octets = vec![0x40, 0x01, 0xfa, 0x04, 0x00, 0x00, 0x01, 0x00];
    octets.extend([249, 0, 0, 0].repeat(IES));
    let found = Message::decode(&octets).unwrap().check();
    let unknown = DeviationKind::UnknownType { ie: (249, 0) };
    let paths: Vec<_> = found
        .iter()
        .filter(|deviation| deviation.kind == unknown)
        .map(|deviation| &deviation.path[..])
        .collect();
    assert_eq!(paths.len(), IES);
    assert_eq!(
        (paths[0], paths[IES - 1]),
        ("/gtpv2c/249/0", "/gtpv2c/249/15999")
    );
}

/// Octets under the name of a row have the instance of the row, and no other.
#[cfg(feature = "tree")]
#[test]
fn octets_in_a_tree_have_the_instance_of_their_row() {
    let read = |bearer: tree::Value| {
        Message::from_tree(&tree!({
            "message": "Modify Bearer Request",
            "header": {"TEID": 1, "Sequence Number": 1},
            "ies": {"Bearer Contexts to be removed": [bearer]},
        }))
    };
    // A Bearer Context of instance 1, with an EPS Bearer ID
    let octets = "4900010005";
    let expected = "482200110000000100000100".to_owned() + "5d000501" + octets;
    for bearer in [
        tree!({"octets": octets}),
        tree!({"octets": octets, "Instance": 1}),
    ] {
        let message = read(bearer).unwrap();
        assert_eq!(hex::encode(message.encode().unwrap()), expected);
    }
    let error = read(tree!({"octets": octets, "Instance": 0})).unwrap_err();
    let error = error.to_string();
    assert!(error.contains("expected the key (93, 1)"), "{error}");
}

/// Type 254 retains the two extension octets in its value (§8.2.1A).
#[test]
fn an_ie_type_extension_stays_with_its_payload() {
    for value in [&[0x01, 0x02, 0xab][..], &[0x01][..], &[]] {
        let mut echo = EchoRequest::new(1);
        echo.raw.push(RawIe::new(254, 3, value));
        let octets = Message::path(1, echo).encode().unwrap();
        let (_, _, mut ies) = framing::message_ies(&octets).unwrap();
        let ie = ies.nth(1).unwrap().unwrap();
        assert_eq!((ie.ie_type, ie.instance, ie.value), (254, 3, value));
        let decoded = round_trip(&octets);
        let raw = &decoded.body::<EchoRequest>().unwrap().raw[0];
        assert_eq!(
            (raw.ie_type, raw.instance, &raw.octets[..]),
            (254, 3, value)
        );
        assert!(
            decoded
                .check()
                .iter()
                .any(|d| d.kind == DeviationKind::UnknownType { ie: (254, 3) })
        );
    }
    let mut echo = EchoRequest::new(1);
    echo.raw.push(RawIe::new(258, 3, [0xab]));
    let error = Message::path(1, echo).encode().unwrap_err();
    assert!(matches!(
        error,
        Error::HeaderField {
            field: "IE Type",
            value: 258
        }
    ));
}

fn check_appended_bearer(recovery: &[u8]) {
    // The last received Bearer Context has no value and remains a raw IE.
    let packet = |added: &[u8]| {
        let mut wire = hex::decode(concat!(
            "482200000000000100000200",
            "5d0005004900010005",
            "f9000100a5",
        ))
        .unwrap();
        wire.extend_from_slice(recovery);
        wire.extend_from_slice(&hex::decode("5d00050049000100065d000000").unwrap());
        wire.extend_from_slice(added);
        wire.extend_from_slice(&[0xf8, 0, 1, 0, 0xb6]);
        let length = u16::try_from(wire.len() - 4).unwrap();
        wire[2..4].copy_from_slice(&length.to_be_bytes());
        wire
    };
    let wire = packet(&[]);
    let mut message = Message::decode(&wire).unwrap();
    assert_eq!(message.encode().unwrap(), wire);
    let request = message.body_mut::<ModifyBearerRequest>().unwrap();
    let added = BearerContextToBeModifiedInModifyBearerRequest::new(7);
    request.push_bearer_contexts_to_be_modified(added);
    let edited = message.encode().unwrap();
    let decoded = Message::decode(&edited).unwrap();
    let bearers = &decoded
        .body::<ModifyBearerRequest>()
        .unwrap()
        .bearer_contexts_to_be_modified;
    let ids: Vec<_> = bearers.iter().map(|b| b.eps_bearer_id().unwrap()).collect();
    assert_eq!(ids, [5, 6, 7]);
    assert_eq!(edited, packet(&hex::decode("5d0005004900010007").unwrap()));
}

#[test]
fn an_appended_bearer_follows_the_last_received_occurrence() {
    check_appended_bearer(&[]);
}

#[test]
fn an_appended_bearer_stays_after_bearers_on_either_side_of_recovery() {
    // Recovery follows Bearer Contexts in Table 7.2.7-1, but can divide them on the wire.
    check_appended_bearer(&[3, 0, 1, 0, 7]);
}
