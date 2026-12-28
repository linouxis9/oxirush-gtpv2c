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

//! Datagram framing and the error responses of TS 29.274 §§5.5.1 and 7.7.3.

use oxirush_gtpv2c::*;

fn pairs() -> [[OwnedMessage; 2]; 2] {
    let accepted = CauseValue::RequestAccepted;
    let session = BearerContextCreatedInCreateSessionResponse::new(5, accepted);
    let response = CreateSessionResponse::new(accepted, [session]);
    let tft = EpsBearerLevelTrafficFlowTemplate::decode(&[0x21, 0x31, 16, 2, 0x30, 17]).unwrap();
    let qos = BearerLevelQualityOfService::new(9).with_priority_level(8);
    let bearer = BearerContextInCreateBearerRequest::new(0, tft, qos);
    let create = CreateBearerRequest::new(5, [bearer]);
    let created = BearerContextInCreateBearerResponse::new(6, accepted);
    let answer = CreateBearerResponse::new(accepted, [created]);
    let modify = ModifyBearerRequest::default().with_rat_type(RatTypeValue::Eutran);
    [
        [
            Message::tunnel(1, 1, response),
            Message::tunnel(1, 2, create),
        ],
        [Message::tunnel(2, 2, answer), Message::tunnel(2, 3, modify)],
    ]
}

#[test]
fn the_overall_length_error_belongs_to_the_second_message() {
    for pair in pairs() {
        let start = pair[0].encode().unwrap().len();
        let mut octets = Vec::new();
        Message::encode_datagram(&pair, &mut octets).unwrap();
        let length = u16::try_from(octets.len() - start - 4).unwrap();
        for wrong in [length - 1, length + 1] {
            octets[start + 2..start + 4].copy_from_slice(&wrong.to_be_bytes());
            let parts = Message::decode_datagram(&octets);
            let [Ok(first), Err(error)] = &parts[..] else {
                panic!("expected a response followed by a length error")
            };
            assert_eq!(first.header.sequence, pair[0].header.sequence);
            assert!(first.check().is_empty());
            assert_eq!(
                error.answer(),
                Some(Cause::new(CauseValue::InvalidOverallLength))
            );
            let Error::MessageLength {
                header,
                message_type,
                length: declared,
                available,
                carrier,
            } = error
            else {
                panic!("expected an overall length error")
            };
            assert_eq!(header.sequence, pair[1].header.sequence);
            assert_eq!(*message_type, pair[1].body.message_type());
            assert_eq!(*declared, wrong);
            assert_eq!(*available, usize::from(length));
            assert_eq!(*carrier, Some(pair[0].body.message_type()));
            let alone = Message::decode(&octets[start..]).unwrap_err();
            assert_eq!(alone.answer(), Some(Cause::new(CauseValue::InvalidLength)));
        }
    }
}

#[test]
fn the_message_length_is_checked_before_the_ie_length() {
    let mut octets = hex::decode("4820000c00000000000001000100010000").unwrap();
    let invalid = Cause::new(CauseValue::InvalidLength);
    let error = Message::decode(&octets).unwrap_err();
    assert_eq!(error.answer(), Some(invalid.clone()));
    assert_eq!(Message::decode_owned(&octets).unwrap_err(), error);
    octets.pop();
    let error = Message::decode(&octets).unwrap_err();
    assert_eq!(
        error.answer(),
        Some(invalid.with_offending_ie(OffendingIe::new(1, 0)))
    );
}

#[test]
fn an_incomplete_header_gets_no_answer() {
    for octets in ["5821000800000001000001", "582100080000000100000100485f"] {
        let octets = hex::decode(octets).unwrap();
        let messages = Message::decode_datagram(&octets);
        let last = messages.last().unwrap().as_ref().unwrap_err();
        assert!(matches!(last, Error::TooShort { .. }));
        assert_eq!(last.answer(), None);
    }
}

#[test]
fn repacking_a_response_alone_clears_the_p_flag() {
    for pair in pairs() {
        let mut octets = Vec::new();
        Message::encode_datagram(&pair, &mut octets).unwrap();
        let parts = Message::decode_datagram(&octets);
        let [Ok(response), Ok(request)] = &parts[..] else {
            panic!("expected both messages")
        };
        assert!(response.header.piggybacked);
        assert!(!request.header.piggybacked);
        let mut single = Vec::new();
        Message::encode_datagram(std::slice::from_ref(response), &mut single).unwrap();
        assert_eq!(single, pair[0].encode().unwrap());
        // The low-level writer preserves an explicit P flag.
        assert_eq!(response.encode().unwrap(), octets[..single.len()]);
    }
}

#[test]
fn the_p_flag_announces_one_specific_request() {
    for pair in pairs() {
        let mut wire = Vec::new();
        Message::encode_datagram(&pair, &mut wire).unwrap();
        assert_eq!(framing::check_piggyback(&wire), None);
        let boundary = pair[0].encode().unwrap().len();
        let wrong = |bytes: &[u8]| {
            let problem = framing::check_piggyback(bytes).unwrap();
            assert_eq!(problem.path, "/header/P");
            assert_eq!(problem.clause, "5.5.1");
            assert_eq!(problem.answer(), None);
        };
        wrong(&wire[..boundary]);
        let request_type = wire[boundary + 1];
        wire[boundary + 1] = if request_type == 95 { 34 } else { 95 };
        wrong(&wire);
        wire[boundary + 1] = request_type;
        wire[boundary] |= 0x10;
        wrong(&wire);
        let third = wire.len();
        wire.extend_from_within(boundary..);
        wire[third] &= !0x10;
        assert_eq!(Message::decode_datagram(&wire).len(), 3);
        wrong(&wire);
    }
}

#[test]
fn either_message_can_have_an_ie_error() {
    for pair in pairs() {
        let start = pair[0].encode().unwrap().len();
        let mut wire = Vec::new();
        Message::encode_datagram(&pair, &mut wire).unwrap();
        // Keep both message lengths. Overrun the first IE of each message in turn.
        for (index, pos) in [(0, 12), (1, start + 12)] {
            let mut damaged = wire.clone();
            damaged[pos + 1..pos + 3].copy_from_slice(&u16::MAX.to_be_bytes());
            let parts = Message::decode_datagram(&damaged);
            let error = parts[index].as_ref().unwrap_err();
            assert!(matches!(error, Error::Ies { .. }));
            assert!(parts[1 - index].is_ok());
            if index == 0 {
                assert_eq!(error.answer(), None);
            } else {
                let ie = OffendingIe::new(damaged[pos], 0);
                assert_eq!(
                    error.answer(),
                    Some(Cause::new(CauseValue::InvalidLength).with_offending_ie(ie))
                );
            }
        }
    }
}
