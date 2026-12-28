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

//! Ordinary S11 and S5 transactions, with a synthetic clock and no sockets.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use oxirush_gtpv2c::peer::{
    Config, Datagram, Error as PeerError, Event, Peer, RecoveryStatus, RequestId, Timeout,
};
use oxirush_gtpv2c::*;

const MME: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);
const SGW: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 2);
const PGW: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 3);
const ENB: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 4);
const OK: CauseValue = CauseValue::RequestAccepted;
const NOW: Duration = Duration::ZERO;
const T3: Duration = Duration::from_secs(2);
const CONFIG: Config = Config {
    t3_response: T3,
    n3_requests: 2,
    remember_for: Duration::from_secs(10),
    max_outstanding: 2,
    max_incoming: 2,
};

fn address(node: Ipv4Addr) -> SocketAddr {
    SocketAddr::new(node.into(), if node == MME { 35001 } else { 2123 })
}

fn peer(node: Ipv4Addr) -> Peer {
    Peer::new(address(node), CONFIG).unwrap()
}

fn setup(
    sender: FTeid,
    bearer: BearerContextToBeCreatedInCreateSessionRequest<'static>,
) -> CreateSessionRequest<'static> {
    let plmn = Plmn::new("208", "93").unwrap();
    let apn = Apn::new("internet.mnc093.mcc208.gprs").unwrap();
    let location = Uli::default().with_tai(plmn, 1).with_ecgi(plmn, 0x1234);
    CreateSessionRequest::new(RatTypeValue::Eutran, sender, apn, [bearer])
        .with_imsi(Imsi::new("208930000000001").unwrap())
        .with_user_location_information(location)
        .with_serving_network(ServingNetwork::new(plmn))
        .with_selection_mode(SelectionModeValue::MsOrNetworkProvidedApnSubscriptionVerified)
        .with_pdn_type(PdnTypeValue::Ipv4)
        .with_pdn_address_allocation(Paa::ipv4(Ipv4Addr::UNSPECIFIED))
        .with_maximum_apn_restriction(0)
        .with_aggregate_maximum_bit_rate(Ambr::new(10_000, 20_000))
        .with_recovery(1)
}

fn create() -> OwnedMessage {
    let bearer = BearerContextToBeCreatedInCreateSessionRequest::new(
        5,
        BearerLevelQualityOfService::new(9, 8),
    );
    let mme = FTeid::ipv4(InterfaceType::S11MmeGtpC, 11, MME);
    let pgw = FTeid::ipv4(InterfaceType::S5S8PgwGtpC, 0, PGW);
    let request = setup(mme, bearer).with_pgw_control_plane_f_teid(pgw);
    Message::tunnel(0, 1, request)
}

fn release(teid: u32, sequence: u32) -> OwnedMessage {
    Message::tunnel(
        teid,
        sequence,
        DeleteSessionRequest::default().with_linked_eps_bearer_id(5),
    )
}

fn incoming<'wire>(
    peer: &mut Peer,
    now: Duration,
    tx: Datagram<'wire>,
) -> (RequestId, Message<'wire>) {
    let Event::Request { id, message } = peer.receive(now, tx.source, tx.octets).unwrap() else {
        panic!("expected a request")
    };
    let message = message.unwrap();
    assert!(message.check().is_empty());
    (id, message)
}

fn replied<'wire>(peer: &mut Peer, now: Duration, tx: Datagram<'wire>) -> Message<'wire> {
    let Event::Reply {
        message,
        deviations,
    } = peer.receive(now, tx.source, tx.octets).unwrap()
    else {
        panic!("expected a response")
    };
    assert!(deviations.is_empty());
    message
}

#[test]
fn the_sgw_can_wait_for_s5_before_replying_on_s11() {
    let (mut mme, mut sgw, mut pgw) = (peer(MME), peer(SGW), peer(PGW));

    // The two legs are separate transactions. The SGW chooses every forwarded field.
    let tx = mme.request(NOW, SGW.into(), 11, &create()).unwrap();
    assert_eq!((tx.source, tx.destination), (address(MME), address(SGW)));
    let (s11, initial) = incoming(&mut sgw, NOW, tx);
    let initial = initial.as_create_session_request().unwrap();
    let mme_teid = initial.sender_f_teid_for_control_plane().unwrap().teid;
    let default = &initial.bearer_contexts_to_be_created().unwrap()[0];
    let ebi = default.eps_bearer_id().unwrap();
    let bearer = BearerContextToBeCreatedInCreateSessionRequest::new(
        ebi,
        default.bearer_level_qos().unwrap().clone(),
    )
    .with_s5_s8_u_sgw_f_teid(FTeid::ipv4(InterfaceType::S5S8SgwGtpU, 201, SGW));
    let request = setup(FTeid::ipv4(InterfaceType::S5S8SgwGtpC, 21, SGW), bearer);
    let tx = sgw
        .request(NOW, PGW.into(), 21, &Message::tunnel(0, 7, request))
        .unwrap();
    let (s5, request) = incoming(&mut pgw, NOW, tx);
    let sgw_teid = request
        .as_create_session_request()
        .unwrap()
        .sender_f_teid_for_control_plane()
        .unwrap()
        .teid;
    let control = FTeid::ipv4(InterfaceType::S5S8PgwGtpC, 31, PGW);
    let bearer = BearerContextCreatedInCreateSessionResponse::new(ebi, OK)
        .with_s5_s8_u_pgw_f_teid(FTeid::ipv4(InterfaceType::S5S8PgwGtpU, 301, PGW));
    let session = CreateSessionResponse::new(OK, [bearer])
        .with_pgw_control_plane_f_teid(control)
        .with_pdn_address_allocation(Paa::ipv4(Ipv4Addr::new(198, 51, 100, 1)))
        .with_apn_restriction(0)
        .with_recovery(2);
    let tx = pgw
        .reply(NOW, s5, &Message::tunnel(sgw_teid, s5.sequence(), session))
        .unwrap();
    let message = replied(&mut sgw, NOW, tx);
    let session = message.as_create_session_response().unwrap();
    let control = session.pgw_control_plane_f_teid().unwrap();
    let pgw_teid = control.teid;
    let s1u = FTeid::ipv4(InterfaceType::S1uSgwGtpU, 202, SGW);
    let pgw_user = session.bearer_contexts_created().unwrap()[0]
        .s5_s8_u_pgw_f_teid()
        .unwrap();
    let bearer = BearerContextCreatedInCreateSessionResponse::new(ebi, OK)
        .with_s1_u_sgw_f_teid(s1u)
        .with_s5_s8_u_pgw_f_teid(pgw_user.clone());
    let session = CreateSessionResponse::new(OK, [bearer])
        .with_sender_f_teid_for_control_plane(FTeid::ipv4(InterfaceType::S11S4SgwGtpC, 22, SGW))
        .with_pgw_control_plane_f_teid(control.clone())
        .with_pdn_address_allocation(session.pdn_address_allocation().unwrap().clone())
        .with_apn_restriction(0)
        .with_recovery(1);
    let tx = sgw
        .reply(
            NOW,
            s11,
            &Message::tunnel(mme_teid, s11.sequence(), session),
        )
        .unwrap();
    assert_eq!((tx.source, tx.destination), (address(SGW), address(MME)));
    let message = replied(&mut mme, NOW, tx);
    let response = message.as_create_session_response().unwrap();
    assert_eq!(
        response.bearer_contexts_created().unwrap()[0]
            .s1_u_sgw_f_teid()
            .unwrap()
            .teid,
        202
    );
    let s11_teid = response.sender_f_teid_for_control_plane().unwrap().teid;

    // The MME supplies the eNodeB's S1-U address after setting up the radio bearer.
    let bearer = BearerContextToBeModifiedInModifyBearerRequest::new(ebi)
        .with_s1_enodeb_f_teid(FTeid::ipv4(InterfaceType::S1uEnodebGtpU, 101, ENB));
    let request = ModifyBearerRequest::default().with_bearer_contexts_to_be_modified(bearer);
    let tx = mme
        .request(
            NOW,
            SGW.into(),
            mme_teid,
            &Message::tunnel(s11_teid, 2, request),
        )
        .unwrap();
    let (id, request) = incoming(&mut sgw, NOW, tx);
    let bearer = &request
        .as_modify_bearer_request()
        .unwrap()
        .bearer_contexts_to_be_modified()
        .unwrap()[0];
    assert_eq!(bearer.s1_enodeb_f_teid().unwrap().ipv4, Some(ENB));
    let modified = BearerContextModifiedInModifyBearerResponse::new(ebi, OK);
    let response = ModifyBearerResponse::new(OK).with_bearer_contexts_modified(modified);
    let tx = sgw
        .reply(NOW, id, &Message::tunnel(mme_teid, id.sequence(), response))
        .unwrap();
    let message = replied(&mut mme, NOW, tx);
    assert_eq!(message.cause(), Some(OK));

    // Release on S11 and S5. Expire the first two incoming transactions before reusing a slot.
    let now = CONFIG.remember_for;
    let mut request = release(s11_teid, 3);
    request
        .as_delete_session_request_mut()
        .unwrap()
        .set_indication_flags(Indication {
            oi: true,
            ..Indication::default()
        });
    let tx = mme.request(now, SGW.into(), mme_teid, &request).unwrap();
    let (s11, request) = incoming(&mut sgw, now, tx);
    assert_eq!(
        request
            .as_delete_session_request()
            .unwrap()
            .linked_eps_bearer_id()
            .unwrap(),
        ebi
    );
    let tx = sgw
        .request(now, PGW.into(), sgw_teid, &release(pgw_teid, 8))
        .unwrap();
    let (s5, request) = incoming(&mut pgw, now, tx);
    assert_eq!(request.header.teid, Some(31));
    let response = Message::tunnel(sgw_teid, s5.sequence(), DeleteSessionResponse::new(OK));
    let tx = pgw.reply(now, s5, &response).unwrap();
    let message = replied(&mut sgw, now, tx);
    let response = Message::tunnel(
        mme_teid,
        s11.sequence(),
        DeleteSessionResponse::new(message.cause().unwrap()),
    );
    let tx = sgw.reply(now, s11, &response).unwrap();
    let message = replied(&mut mme, now, tx);
    assert_eq!((message.header.sequence, message.cause()), (3, Some(OK)));
    assert_eq!(mme.next_timeout(), None);
    assert_eq!(sgw.next_timeout(), None);
}

#[test]
fn t3_repeats_the_entire_datagram_then_reports_the_expired_request() {
    let mut mme = peer(MME);
    let mut message = release(22, 7);
    message.header.priority = Some(3);
    let original = mme.request(NOW, SGW.into(), 11, &message).unwrap();
    let wire = original.octets.to_vec();
    assert_eq!(mme.next_timeout(), Some(T3));
    assert!(mme.poll_timeout(Duration::from_millis(1999)).is_none());
    for retry in 1..=2 {
        let Timeout::Retry(tx) = mme.poll_timeout(T3 * retry).unwrap() else {
            panic!()
        };
        assert_eq!((tx.source, tx.destination), (address(MME), address(SGW)));
        assert_eq!(tx.octets, wire);
        assert!(mme.poll_timeout(T3 * retry).is_none());
    }
    let Timeout::Expired {
        request_type: 36,
        sequence,
        destination,
    } = mme.poll_timeout(T3 * 3).unwrap()
    else {
        panic!()
    };
    assert_eq!((sequence, destination), (7, address(SGW)));
    assert!(mme.poll_timeout(T3 * 3).is_none());
    assert_eq!(mme.next_timeout(), None);
    let late = Message::tunnel(11, 7, DeleteSessionResponse::new(OK))
        .encode()
        .unwrap();
    assert!(matches!(
        mme.receive(T3 * 3, address(SGW), &late),
        Ok(Event::Ignored)
    ));
}

#[test]
fn the_source_sequence_and_response_type_must_match() {
    let mut mme = peer(MME);
    mme.request(NOW, SGW.into(), 11, &release(22, 7)).unwrap();
    let response = Message::tunnel(11, 7, DeleteSessionResponse::new(OK));
    let wire = response.encode().unwrap();
    let other_port = SocketAddr::new(SGW.into(), 2124);
    for source in [address(PGW), other_port] {
        assert!(matches!(
            mme.receive(NOW, source, &wire),
            Ok(Event::Ignored)
        ));
    }
    for message in [
        Message::tunnel(11, 8, DeleteSessionResponse::new(OK)),
        Message::tunnel(11, 7, ModifyBearerResponse::new(OK)),
        Message::path(7, VersionNotSupportedIndication::default()),
    ] {
        assert!(matches!(
            mme.receive(NOW, address(SGW), &message.encode().unwrap()),
            Ok(Event::Ignored)
        ));
    }
    assert_eq!(mme.next_timeout(), Some(T3));
    let Event::Reply { message, .. } = mme.receive(NOW, address(SGW), &wire).unwrap() else {
        panic!()
    };
    assert_eq!(message, response);
    assert_eq!(mme.next_timeout(), None);
    assert!(matches!(
        mme.receive(NOW, address(SGW), &wire),
        Ok(Event::Ignored)
    ));
}

#[test]
fn a_malformed_matching_reply_stops_retries_and_notifies_the_caller() {
    let mut mme = peer(MME);
    let start = |mme: &mut Peer| {
        mme.request(NOW, SGW.into(), 11, &release(22, 7)).unwrap();
    };
    start(&mut mme);
    let mut wire = Message::tunnel(11, 7, DeleteSessionResponse::new(OK))
        .encode()
        .unwrap();
    wire.pop();
    let event = mme.receive(NOW, address(SGW), &wire).unwrap();
    assert!(matches!(
        event,
        Event::Failed {
            sequence: 7,
            error: PeerError::Codec(Error::MessageLength { .. })
        }
    ));
    assert_eq!(mme.next_timeout(), None);
    start(&mut mme);
    let no_cause = Message::tunnel(11, 7, DeleteSessionResponse::default())
        .encode()
        .unwrap();
    let Event::Reply {
        message,
        deviations,
    } = mme.receive(NOW, address(SGW), &no_cause).unwrap()
    else {
        panic!()
    };
    assert_eq!(message.cause(), None);
    assert!(matches!(
        &deviations[..],
        [Deviation {
            kind: DeviationKind::MandatoryMissing { ie: (2, 0) },
            ..
        }]
    ));
    assert_eq!(mme.next_timeout(), None);
    start(&mut mme);
    let wrong = Message::tunnel(12, 7, DeleteSessionResponse::new(OK))
        .encode()
        .unwrap();
    let event = mme.receive(NOW, address(SGW), &wrong).unwrap();
    assert!(matches!(
        event,
        Event::Failed {
            sequence: 7,
            error: PeerError::WrongTeid
        }
    ));
    assert!(mme.poll_timeout(T3).is_none());
}

#[test]
fn zero_teid_is_allowed_for_unknown_context_and_protocol_errors() {
    for cause in [
        OK,
        CauseValue::ContextNotFound,
        CauseValue::InvalidLength,
        CauseValue::NoResourcesAvailable,
    ] {
        let mut mme = peer(MME);
        mme.request(NOW, SGW.into(), 11, &release(22, 7)).unwrap();
        let reply = Message::tunnel(0, 7, DeleteSessionResponse::new(cause))
            .encode()
            .unwrap();
        let event = mme.receive(NOW, address(SGW), &reply).unwrap();
        if matches!(
            cause,
            CauseValue::ContextNotFound | CauseValue::InvalidLength
        ) {
            assert!(matches!(event, Event::Reply { .. }));
        } else {
            assert!(matches!(
                event,
                Event::Failed {
                    error: PeerError::WrongTeid,
                    ..
                }
            ));
        }
        assert_eq!(mme.next_timeout(), None);
    }
}

#[test]
fn only_identical_duplicates_get_the_original_reply() {
    let mut sgw = peer(SGW);
    let from = address(MME);
    let wire = create().encode().unwrap();
    let Event::Request { id, .. } = sgw.receive(NOW, from, &wire).unwrap() else {
        panic!()
    };
    assert_eq!(id.sequence(), 1);
    assert!(matches!(
        sgw.receive(NOW, from, &wire),
        Ok(Event::Duplicate)
    ));
    let changed = release(22, 1).encode().unwrap();
    assert!(matches!(
        sgw.receive(NOW, from, &changed),
        Err(PeerError::SequenceInUse)
    ));
    let rejected = CreateSessionResponse::rejected(CauseValue::NoResourcesAvailable);
    for wrong in [
        Message::tunnel(11, 2, rejected.clone()),
        Message::tunnel(11, 1, DeleteSessionResponse::new(OK)),
        Message::tunnel(12, 1, rejected.clone()),
    ] {
        assert!(sgw.reply(NOW, id, &wrong).is_err());
    }
    let reply = Message::tunnel(11, 1, rejected);
    let sent = sgw.reply(NOW, id, &reply).unwrap().octets.to_vec();
    assert!(sgw.reply(NOW, id, &reply).is_err());
    let Event::Replay(tx) = sgw.receive(T3, from, &wire).unwrap() else {
        panic!()
    };
    assert_eq!((tx.source, tx.destination), (address(SGW), address(MME)));
    assert_eq!(tx.octets, sent);
    let later = CONFIG.remember_for;
    let Event::Request { id: current, .. } = sgw.receive(later, from, &wire).unwrap() else {
        panic!()
    };
    assert_ne!(current, id);
    assert!(sgw.reply(later, id, &reply).is_err());
    sgw.reply(later, current, &reply).unwrap();
}

/// A sequence number is unique among the outstanding requests only (§7.6): once a request has
/// its answer, another one can take its number.
#[test]
fn a_new_request_can_take_the_number_of_an_answered_one() {
    let mut sgw = peer(SGW);
    let from = address(MME);
    let request = |sgw: &mut Peer, now, octets: &[u8]| match sgw.receive(now, from, octets) {
        Ok(Event::Request { id, .. }) => id,
        other => panic!("expected a request, got {other:?}"),
    };
    let first = request(&mut sgw, NOW, &create().encode().unwrap());
    let rejected = CreateSessionResponse::rejected(CauseValue::NoResourcesAvailable);
    sgw.reply(NOW, first, &Message::tunnel(11, 1, rejected))
        .unwrap();
    let release = release(22, 1).encode().unwrap();
    let second = request(&mut sgw, T3, &release);
    assert_ne!(first, second);
    // The first request expires, and not the second one
    let event = sgw.receive(CONFIG.remember_for, from, &release);
    assert!(matches!(event, Ok(Event::Duplicate)));
}

#[test]
fn a_malformed_request_can_be_answered_explicitly() {
    let mut sgw = peer(SGW);
    let mut wire = create().encode().unwrap();
    wire.pop();
    let Event::Request {
        id,
        message: Err(error),
    } = sgw.receive(NOW, address(MME), &wire).unwrap()
    else {
        panic!()
    };
    let rejection = CreateSessionResponse::rejected(error.answer().unwrap());
    let tx = sgw
        .reply(NOW, id, &Message::tunnel(0, id.sequence(), rejection))
        .unwrap();
    let message = Message::decode(tx.octets).unwrap();
    assert_eq!(
        (message.header.sequence, message.cause()),
        (1, Some(CauseValue::InvalidLength))
    );
}

#[test]
fn outgoing_numbers_are_unique_per_local_endpoint_and_both_limits_hold() {
    let mut mme = peer(MME);
    mme.request(NOW, SGW.into(), 11, &release(22, 1)).unwrap();
    assert!(matches!(
        mme.request(NOW, PGW.into(), 12, &release(31, 1)),
        Err(PeerError::SequenceInUse)
    ));
    mme.request(NOW, SGW.into(), 12, &release(23, 2)).unwrap();
    assert!(matches!(
        mme.request(NOW, SGW.into(), 13, &release(24, 3)),
        Err(PeerError::Full)
    ));
    let mut sgw = peer(SGW);
    let wire = release(22, 1).encode().unwrap();
    let from = address(MME);
    let other = SocketAddr::new(MME.into(), 35002);
    for source in [from, other] {
        assert!(matches!(
            sgw.receive(NOW, source, &wire),
            Ok(Event::Request { .. })
        ));
    }
    let third = release(23, 2).encode().unwrap();
    assert!(matches!(
        sgw.receive(NOW, from, &third),
        Err(PeerError::Full)
    ));
    assert!(matches!(
        sgw.receive(NOW, from, &wire),
        Ok(Event::Duplicate)
    ));
    assert!(matches!(
        sgw.receive(CONFIG.remember_for, from, &third),
        Ok(Event::Request { .. })
    ));
}

#[test]
fn outgoing_requests_must_fit_the_endpoint_and_procedure() {
    let mut mme = peer(MME);
    for request in [
        release(22, 0x80_0001),
        release(0, 1),
        Message::path(1, EchoRequest::new(7)),
        Message::tunnel(22, 1, CreateSessionRequest::default()),
    ] {
        assert!(mme.request(NOW, SGW.into(), 11, &request).is_err());
    }
    assert!(mme.request(NOW, SGW.into(), 12, &create()).is_err());
    assert!(
        mme.request(NOW, IpAddr::V6(Ipv6Addr::LOCALHOST), 11, &create())
            .is_err()
    );
    let mut request = create();
    let dual = FTeid::dual(InterfaceType::S11MmeGtpC, 11, MME, Ipv6Addr::LOCALHOST);
    request
        .as_create_session_request_mut()
        .unwrap()
        .set_sender_f_teid_for_control_plane(dual);
    assert!(mme.request(NOW, SGW.into(), 11, &request).is_err());
    assert_eq!(mme.next_timeout(), None);
    mme.request(NOW, SGW.into(), 11, &create()).unwrap();
}

#[test]
fn wrong_versions_are_identified_before_parsing_the_header() {
    let mut sgw = peer(SGW);
    assert!(matches!(
        sgw.receive(NOW, address(MME), &[0x28]),
        Ok(Event::Ignored)
    ));
    assert!(matches!(
        sgw.receive(NOW, address(MME), &[0x68]),
        Err(PeerError::Version(3))
    ));
    assert!(matches!(
        sgw.receive(NOW, address(MME), &[0x48]),
        Err(PeerError::Codec(Error::TooShort { .. }))
    ));
}

#[test]
fn the_ipv6_reply_uses_the_initial_source_even_if_the_f_teid_has_another_address() {
    let source: SocketAddr = "[2001:db8::1]:4000".parse().unwrap();
    let destination: SocketAddr = "[2001:db8::2]:2123".parse().unwrap();
    let mut mme = Peer::new(source, CONFIG).unwrap();
    let mut sgw = Peer::new(destination, CONFIG).unwrap();
    let sender = FTeid::ipv6(
        InterfaceType::S11MmeGtpC,
        11,
        "2001:db8::3".parse().unwrap(),
    );
    let mut request = create();
    request
        .as_create_session_request_mut()
        .unwrap()
        .set_sender_f_teid_for_control_plane(sender);
    let tx = mme.request(NOW, destination.ip(), 11, &request).unwrap();
    assert_eq!(tx.destination, destination);
    let (id, _) = incoming(&mut sgw, NOW, tx);
    let response = CreateSessionResponse::rejected(CauseValue::NoResourcesAvailable);
    let reply = Message::tunnel(11, id.sequence(), response);
    let tx = sgw.reply(NOW, id, &reply).unwrap();
    assert_eq!((tx.source, tx.destination), (destination, source));
    assert_eq!(replied(&mut mme, NOW, tx), reply);
}

#[test]
fn simultaneous_timers_are_independent_without_retries() {
    let config = Config {
        n3_requests: 0,
        ..CONFIG
    };
    let mut mme = Peer::new(address(MME), config).unwrap();
    for seq in [3, 5] {
        mme.request(NOW, SGW.into(), 11, &release(22, seq)).unwrap();
    }
    let wire = Message::tunnel(11, 3, DeleteSessionResponse::new(OK))
        .encode()
        .unwrap();
    assert!(matches!(
        mme.receive(NOW, address(SGW), &wire),
        Ok(Event::Reply { .. })
    ));
    assert_eq!(mme.next_timeout(), Some(T3));
    assert!(matches!(
        mme.poll_timeout(T3),
        Some(Timeout::Expired { sequence: 5, .. })
    ));
    assert_eq!(mme.next_timeout(), None);
}

// Path management (§7.1) uses the same transaction table as session requests.
// New probes are spaced per path. T3 still resends the original octets.
const MINUTE: Duration = Duration::from_secs(60);

fn echo(sequence: u32) -> OwnedMessage {
    Message::path(sequence, EchoRequest::new(4))
}

#[test]
fn echo_uses_the_request_port_and_replays_the_same_answer() {
    let (mut mme, mut sgw) = (peer(MME), peer(SGW));
    let mut path = mme.echo_path(SGW.into()).unwrap();
    let tx = mme.echo(NOW, &mut path, &echo(7)).unwrap();
    assert_eq!((tx.source, tx.destination), (address(MME), address(SGW)));
    assert_eq!(
        tx.octets,
        hex::decode("40010009000007000300010004").unwrap()
    );
    let (id, received) = incoming(&mut sgw, NOW, tx);
    assert_eq!(received.recovery(), Some(4));
    assert_eq!(received.header.teid, None);
    assert!(matches!(
        sgw.receive(NOW, tx.source, tx.octets),
        Ok(Event::Duplicate)
    ));
    let wrong = Message::tunnel(1, id.sequence(), EchoResponse::new(9));
    assert_eq!(
        sgw.reply(NOW, id, &wrong).unwrap_err(),
        PeerError::WrongTeid
    );
    let response = Message::path(id.sequence(), EchoResponse::new(9));
    let reply = sgw.reply(NOW, id, &response).unwrap();
    assert_eq!(
        (reply.source, reply.destination),
        (address(SGW), address(MME))
    );
    let wire = reply.octets.to_vec();
    let Event::Replay(replay) = sgw.receive(NOW, tx.source, tx.octets).unwrap() else {
        panic!("missing cached echo reply")
    };
    assert_eq!(replay.octets, wire);
    assert_eq!(replay.destination, address(MME));
    let response = replied(&mut mme, NOW, replay);
    assert_eq!(response.header.teid, None);
    assert_eq!(response.recovery(), Some(9));
    assert_eq!(mme.next_timeout(), None);
    assert!(matches!(
        mme.receive(NOW, address(SGW), &wire),
        Ok(Event::Ignored)
    ));
}

#[test]
fn an_echo_request_without_recovery_gets_a_normal_echo_response() {
    let mut sgw = peer(SGW);
    let mut path = sgw.echo_path(MME.into()).unwrap();
    let wire = Message::path(5, EchoRequest::default()).encode().unwrap();
    let Event::Request { id, message } = sgw.receive(NOW, address(MME), &wire).unwrap() else {
        panic!("an Echo Request still needs a reply")
    };
    let request = message.unwrap();
    let missing = request.check();
    assert!(matches!(
        &missing[..],
        [Deviation {
            kind: DeviationKind::MandatoryMissing { ie: (3, 0) },
            cause: None,
            ..
        }]
    ));
    assert_eq!(path.observe(MME.into(), &request), None);
    assert_eq!(path.recovery(), None);
    let response = Message::path(id.sequence(), EchoResponse::new(8));
    let reply = sgw.reply(NOW, id, &response).unwrap();
    let decoded = Message::decode(reply.octets).unwrap();
    assert_eq!(decoded.recovery(), Some(8));
    assert_eq!(decoded.cause(), None);
}

#[test]
fn repeated_recovery_uses_the_first_occurrence() {
    let mut mme = peer(MME);
    let mut path = mme.echo_path(SGW.into()).unwrap();
    mme.echo(NOW, &mut path, &echo(9)).unwrap();
    let mut response = EchoResponse::new(5);
    response.raw.push(RawIe::new(3, 0, [8]));
    let wire = Message::path(9, response).encode().unwrap();
    let Event::Reply {
        message,
        deviations,
    } = mme.receive(NOW, address(SGW), &wire).unwrap()
    else {
        panic!("expected Echo Response")
    };
    assert!(matches!(
        &deviations[..],
        [Deviation {
            kind: DeviationKind::Repeated { ie: (3, 0) },
            ..
        }]
    ));
    assert_eq!(message.recovery(), Some(5));
    assert_eq!(path.recovery(), None);
    assert_eq!(
        path.observe(SGW.into(), &message),
        Some(RecoveryStatus::First)
    );
    assert_eq!(path.recovery(), Some(5));
}

#[test]
fn a_new_echo_waits_a_minute_but_a_retry_does_not() {
    let mut mme = peer(MME);
    let mut path = mme.echo_path(SGW.into()).unwrap();
    let mut other = mme.echo_path(PGW.into()).unwrap();
    let incomplete = Message::path(7, EchoRequest::default());
    assert!(matches!(
        mme.echo(NOW, &mut path, &incomplete),
        Err(PeerError::Invalid(_))
    ));
    assert!(matches!(
        mme.echo(NOW, &mut path, &release(22, 7)),
        Err(PeerError::Unsupported)
    ));
    assert!(matches!(
        mme.echo(NOW, &mut path, &echo(1 << 23)),
        Err(PeerError::Unsupported)
    ));
    let original = mme.echo(NOW, &mut path, &echo(7)).unwrap().octets.to_vec();
    assert!(matches!(
        mme.request(NOW, SGW.into(), 11, &release(22, 7)),
        Err(PeerError::SequenceInUse)
    ));
    let Some(Timeout::Retry(tx)) = mme.poll_timeout(T3) else {
        panic!("expected retry")
    };
    assert_eq!(tx.octets, original);
    assert_eq!((tx.source, tx.destination), (address(MME), address(SGW)));
    let reply = Message::path(7, EchoResponse::new(9)).encode().unwrap();
    assert!(matches!(
        mme.receive(T3, address(PGW), &reply),
        Ok(Event::Ignored)
    ));
    assert!(matches!(
        mme.receive(T3, address(SGW), &reply),
        Ok(Event::Reply { .. })
    ));
    mme.echo(T3, &mut other, &echo(8)).unwrap();
    assert_eq!(
        mme.echo(MINUTE - Duration::from_secs(1), &mut path, &echo(9))
            .unwrap_err(),
        PeerError::EchoTooSoon(Duration::from_secs(1))
    );
    mme.echo(MINUTE, &mut path, &echo(9)).unwrap();
}

#[test]
fn recovery_observation_reports_rollover_and_ignores_older_values() {
    let mme = peer(MME);
    let mut path = mme.echo_path(SGW.into()).unwrap();
    use RecoveryStatus::*;
    for (received, status, kept) in [
        (255, First, 255),
        (255, Unchanged, 255),
        (0, Restarted, 0),
        (255, Older, 0),
        (128, Ambiguous, 0),
        (2, Restarted, 2),
    ] {
        let response = Message::path(1, EchoResponse::new(received));
        assert_eq!(path.observe(SGW.into(), &response), Some(status));
        assert_eq!(path.recovery(), Some(kept));
    }
}

#[test]
fn sessions_and_other_peers_cannot_mark_an_echo_path_down() {
    let mut mme = peer(MME);
    let mut path = mme.echo_path(SGW.into()).unwrap();
    let mut other = mme.echo_path(PGW.into()).unwrap();
    let initial = Message::path(9, EchoResponse::new(30));
    assert_eq!(
        path.observe(SGW.into(), &initial),
        Some(RecoveryStatus::First)
    );
    assert_eq!(other.observe(SGW.into(), &initial), None);
    assert_eq!(other.recovery(), None);
    mme.request(NOW, SGW.into(), 11, &release(22, 9)).unwrap();
    for n in 1..=3 {
        path.observe_timeout(&mme.poll_timeout(T3 * n).unwrap());
    }
    assert!(!path.is_down());
    mme.echo(MINUTE, &mut other, &echo(10)).unwrap();
    for n in 1..=3 {
        let timeout = mme.poll_timeout(MINUTE + T3 * n).unwrap();
        other.observe_timeout(&timeout);
        path.observe_timeout(&timeout);
        assert_eq!(other.is_down(), n == 3);
        assert!(!path.is_down());
    }
    assert_eq!(other.observe(SGW.into(), &initial), None);
    assert!(other.is_down());
    assert_eq!(other.recovery(), None);
    assert_eq!(path.recovery(), Some(30));
}

#[test]
fn an_echo_response_without_recovery_resets_failures_and_reports_the_error() {
    let mut mme = peer(MME);
    let mut path = mme.echo_path(SGW.into()).unwrap();
    let old = Message::path(1, EchoResponse::new(3));
    path.observe(SGW.into(), &old);
    mme.echo(NOW, &mut path, &echo(2)).unwrap();
    for n in 1..=3 {
        let timeout = mme.poll_timeout(T3 * n).unwrap();
        path.observe_timeout(&timeout);
        assert_eq!(path.is_down(), n > u32::from(CONFIG.n3_requests));
    }
    mme.echo(MINUTE, &mut path, &echo(3)).unwrap();
    let wire = Message::path(3, EchoResponse::default()).encode().unwrap();
    let Event::Reply {
        message,
        deviations,
    } = mme.receive(MINUTE, address(SGW), &wire).unwrap()
    else {
        panic!("expected Echo Response")
    };
    assert!(matches!(
        &deviations[..],
        [Deviation {
            kind: DeviationKind::MandatoryMissing { ie: (3, 0) },
            ..
        }]
    ));
    assert_eq!(mme.next_timeout(), None);
    assert!(path.is_down());
    assert_eq!(path.observe(SGW.into(), &message), None);
    assert!(!path.is_down());
    assert_eq!(path.recovery(), Some(3));
}

#[test]
fn an_echo_path_belongs_to_one_local_endpoint() {
    let mme = peer(MME);
    assert_eq!(
        mme.echo_path(Ipv4Addr::UNSPECIFIED.into()).unwrap_err(),
        PeerError::Configuration
    );
    assert_eq!(
        mme.echo_path(Ipv6Addr::LOCALHOST.into()).unwrap_err(),
        PeerError::AddressFamily
    );
    let mut path = mme.echo_path(SGW.into()).unwrap();
    let mut pgw = peer(PGW);
    assert_eq!(
        pgw.echo(NOW, &mut path, &echo(1)).unwrap_err(),
        PeerError::WrongPath
    );
    assert_eq!(pgw.next_timeout(), None);
}

#[test]
fn the_first_malformed_recovery_cannot_be_replaced_by_a_second_one() {
    let mut mme = peer(MME);
    let mut path = mme.echo_path(SGW.into()).unwrap();
    mme.echo(NOW, &mut path, &echo(4)).unwrap();
    // An empty Recovery followed by a well-formed one (§7.7.10).
    let wire = hex::decode("4002000d00000400030000000300010009").unwrap();
    let Event::Reply {
        message,
        deviations,
    } = mme.receive(NOW, address(SGW), &wire).unwrap()
    else {
        panic!("expected Echo Response")
    };
    // Table 8.1-1 lists Recovery as variable length, so empty content
    // is a value error even though §8.5 specifies one counter octet.
    assert!(
        matches!(
            &deviations[..],
            [
                Deviation {
                    clause: "7.7.8",
                    kind: DeviationKind::NullLength { ie: (3, 0) },
                    ..
                },
                Deviation {
                    clause: "7.7.10",
                    kind: DeviationKind::Repeated { ie: (3, 0) },
                    ..
                },
            ]
        ),
        "{deviations:?}"
    );
    assert_eq!(message.recovery(), None);
    assert_eq!(message.encode().unwrap(), wire);
    assert_eq!(path.observe(SGW.into(), &message), None);
    assert_eq!(path.recovery(), None);
}

#[test]
fn a_session_request_can_report_a_restart_but_does_not_reset_echo_failures() {
    let (mut mme, mut sgw) = (peer(MME), peer(SGW));
    let mut path = sgw.echo_path(MME.into()).unwrap();
    let previous = Message::path(4, EchoResponse::new(0));
    assert_eq!(
        path.observe(MME.into(), &previous),
        Some(RecoveryStatus::First)
    );
    sgw.echo(NOW, &mut path, &echo(5)).unwrap();
    for n in 1..=3 {
        path.observe_timeout(&sgw.poll_timeout(T3 * n).unwrap());
    }
    assert!(path.is_down());
    let tx = mme.request(MINUTE, SGW.into(), 11, &create()).unwrap();
    let (_, request) = incoming(&mut sgw, MINUTE, tx);
    assert_eq!(path.recovery(), Some(0));
    assert_eq!(
        path.observe(MME.into(), &request),
        Some(RecoveryStatus::Restarted)
    );
    assert_eq!(path.recovery(), Some(1));
    assert!(path.is_down());
}

#[test]
fn an_inconsistent_pdn_type_does_not_start_a_transaction() {
    let mut mme = peer(MME);
    let mut request = create();
    let Body::CreateSessionRequest(body) = &mut request.body else {
        unreachable!()
    };
    body.set_pdn_type(PdnTypeValue::Ipv6);
    let Err(PeerError::Invalid(deviation)) = mme.request(NOW, SGW.into(), 11, &request) else {
        panic!("accepted mismatched PDN types");
    };
    assert_eq!(deviation.path, "/gtpv2c/PDN Type");
    assert_eq!(deviation.answer(), None);
    // The corrected request can use the same sequence number.
    mme.request(NOW, SGW.into(), 11, &create()).unwrap();
}
