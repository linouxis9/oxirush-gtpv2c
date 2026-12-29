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
//! The node, with a synthetic clock and no sockets (§7.6).

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use oxirush_gtpv2c::node::*;
use oxirush_gtpv2c::*;

const MME: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);
const SGW: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 2);
const PGW: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 3);
const OK: CauseValue = CauseValue::RequestAccepted;
const NOW: Duration = Duration::ZERO;
const T3: Duration = Duration::from_secs(3);
const KEEP: Duration = Duration::from_secs(24);

fn address(node: Ipv4Addr) -> SocketAddr {
    SocketAddr::new(node.into(), if node == MME { 35001 } else { PORT })
}

fn node() -> Node {
    Node::new(NodeConfig::new(9))
}

fn sent(node: &mut Node) -> Vec<Vec<u8>> {
    std::iter::from_fn(|| node.poll_transmit())
        .map(|datagram| datagram.octets.to_vec())
        .collect()
}

fn events(node: &mut Node) -> Vec<Event> {
    std::iter::from_fn(|| node.poll_event()).collect()
}

/// Passes the datagrams of `from` to `to`, whose events it returns.
fn pass(now: Duration, from: (&mut Node, Ipv4Addr), to: (&mut Node, Ipv4Addr)) -> Vec<Event> {
    while let Some(datagram) = from.0.poll_transmit() {
        assert_eq!(datagram.to, address(to.1));
        to.0.handle_datagram(now, address(from.1), &datagram.octets);
    }
    events(to.0)
}

fn only<T: std::fmt::Debug>(mut list: Vec<T>) -> T {
    assert_eq!(list.len(), 1, "{list:?}");
    list.remove(0)
}

fn request(events: Vec<Event>) -> (Received, OwnedMessage) {
    match only(events) {
        Event::Request { request, message } => (request, message),
        other => panic!("expected a request, got {other:?}"),
    }
}

fn response(events: Vec<Event>) -> (RequestId, OwnedMessage) {
    match only(events) {
        Event::Response {
            request, message, ..
        } => (request, message),
        other => panic!("expected a response, got {other:?}"),
    }
}

fn violation(events: Vec<Event>) -> ViolationKind {
    match only(events) {
        Event::Violation { kind, .. } => kind,
        other => panic!("expected a violation, got {other:?}"),
    }
}

fn release(teid: u32) -> OwnedMessage {
    let body = DeleteSessionRequest::default().with_linked_eps_bearer_id(5);
    Message::tunnel(teid, 0, body)
}

fn released(teid: u32, cause: CauseValue) -> OwnedMessage {
    Message::tunnel(teid, 0, DeleteSessionResponse::new(cause))
}

/// A message without its IEs, which the node does not check.
fn bare(body: impl Into<Body<'static>>) -> OwnedMessage {
    Message::tunnel(1, 0, body)
}

fn with_sequence(mut message: OwnedMessage, sequence: u32) -> Vec<u8> {
    message.header.sequence = sequence;
    message.encode().unwrap()
}

/// Every message type with a reply goes to the peer and back, and only those have an event for
/// it (§4.2.5).
#[test]
fn every_request_of_the_specification_gets_its_response() {
    let mut pairs = 0;
    for number in (0..=u8::MAX).filter(|number| is_initial(*number)) {
        let (mut mme, mut sgw) = (node(), node());
        let octets = |message_type| {
            let teid = [0, 0, 0, 1];
            let head = [0x48, message_type, 0, 8];
            [&head[..], &teid, &[0; 4]].concat()
        };
        let path = |sequence| Message::path(sequence, EchoRequest::new(1));
        let message = match number {
            1 => path(0),
            _ => OwnedMessage::decode_owned(&octets(number)).unwrap(),
        };
        let id = mme.request(NOW, address(SGW), message).unwrap();
        let waits = mme.poll_timeout().is_some();
        let heard = pass(NOW, (&mut mme, MME), (&mut sgw, SGW));
        if number != 1 {
            let (request, message) = request(heard);
            assert_eq!(
                (request.message_type, message.body.message_type()),
                (number, number)
            );
            let answer = OwnedMessage::decode_owned(&octets(number + 1)).unwrap();
            let answered = sgw.respond(NOW, &request, answer);
            assert_eq!(answered.is_ok(), waits, "{number}: {answered:?}");
        }
        let heard = pass(NOW, (&mut sgw, SGW), (&mut mme, MME));
        if waits {
            let (request, message) = response(heard);
            assert_eq!((request, message.body.message_type()), (id, number + 1));
            pairs += 1;
        }
        assert_eq!(mme.poll_timeout(), None);
    }
    // Table 6.1-1 has 45 initial messages. 8 of them have no reply
    assert_eq!(pairs, 37);
}

#[test]
fn t3_repeats_the_entire_datagram_then_reports_the_expired_request() {
    let mut mme = node();
    let mut message = release(22);
    message.header.priority = Some(3);
    let id = mme.request(NOW, address(SGW), message).unwrap();
    let sequence = mme.sequence(id).unwrap();
    let first = only(sent(&mut mme));
    assert_eq!(Message::decode(&first).unwrap().header.sequence, sequence);
    assert_eq!(mme.poll_timeout(), Some(T3));
    mme.handle_timeout(T3 - Duration::from_millis(1));
    assert!(sent(&mut mme).is_empty());
    for retry in 1..=3 {
        mme.handle_timeout(T3 * retry);
        assert_eq!(only(sent(&mut mme)), first);
        assert_eq!(mme.sequence(id), Some(sequence));
    }
    mme.handle_timeout(T3 * 4);
    let expired = Event::Failed {
        request: id,
        to: address(SGW),
        failure: Failure::Timeout,
    };
    assert_eq!(only(events(&mut mme)), expired);
    assert_eq!((mme.poll_timeout(), mme.sequence(id)), (None, None));
    // A late response
    mme.handle_datagram(
        T3 * 4,
        address(SGW),
        &with_sequence(released(11, OK), sequence),
    );
    assert_eq!(
        violation(events(&mut mme)),
        ViolationKind::UnexpectedResponse
    );
}

#[test]
fn the_source_sequence_and_response_type_must_match() {
    let mut mme = node();
    let id = mme.request(NOW, address(SGW), release(22)).unwrap();
    let sequence = mme.sequence(id).unwrap();
    let wire = with_sequence(released(11, OK), sequence);
    let other_port = SocketAddr::new(SGW.into(), 2124);
    let other_type = with_sequence(bare(ModifyBearerResponse::new(OK)), sequence);
    let other_number = with_sequence(released(11, OK), sequence ^ 1);
    for (from, wire) in [
        (address(PGW), &wire),
        (other_port, &wire),
        (address(SGW), &other_type),
        (address(SGW), &other_number),
    ] {
        mme.handle_datagram(NOW, from, wire);
        assert_eq!(
            violation(events(&mut mme)),
            ViolationKind::UnexpectedResponse
        );
    }
    // A socket for both families returns the IPv4 address as an IPv6 address
    let mapped = SocketAddr::new(SGW.to_ipv6_mapped().into(), PORT);
    mme.handle_datagram(NOW, mapped, &wire);
    assert_eq!(response(events(&mut mme)).0, id);
    mme.handle_datagram(NOW, address(SGW), &wire);
    assert_eq!(
        violation(events(&mut mme)),
        ViolationKind::UnexpectedResponse
    );
}

#[test]
fn a_malformed_response_ends_its_request() {
    let mut mme = node();
    let id = mme.request(NOW, address(SGW), release(22)).unwrap();
    let mut wire = with_sequence(released(11, OK), mme.sequence(id).unwrap());
    wire.pop();
    mme.handle_datagram(NOW, address(SGW), &wire);
    let [
        Event::Failed {
            request, failure, ..
        },
        Event::Malformed { error, .. },
    ] = &events(&mut mme)[..]
    else {
        panic!("expected a failed request")
    };
    assert_eq!(
        (*request, failure),
        (id, &Failure::Malformed(error.clone()))
    );
    assert_eq!(mme.poll_timeout(), None);
}

#[test]
fn a_duplicate_request_gets_the_first_answer() {
    let (mut sgw, from) = (node(), address(MME));
    let mut message = release(22);
    message.header.priority = Some(3);
    let wire = with_sequence(message, 1);
    sgw.handle_datagram(NOW, from, &wire);
    let (asked, _) = request(events(&mut sgw));
    let again = |answered| Event::Retransmission {
        from,
        sequence: 1,
        answered,
    };
    sgw.handle_datagram(NOW, from, &wire);
    assert_eq!(only(events(&mut sgw)), again(false));
    // Another request with its number, while it waits
    sgw.handle_datagram(NOW, from, &with_sequence(release(23), 1));
    assert_eq!(
        violation(events(&mut sgw)),
        ViolationKind::ChangedRetransmission
    );
    assert!(sent(&mut sgw).is_empty());

    let wrong = sgw.respond(NOW, &asked, bare(ModifyBearerResponse::new(OK)));
    assert_eq!(wrong, Err(NodeError::WrongResponse));
    assert_eq!(sgw.respond(NOW, &asked, released(11, OK)), Ok(None));
    let answer = only(sent(&mut sgw));
    let header = Message::decode(&answer).unwrap().header;
    assert_eq!((header.sequence, header.priority), (1, Some(3)));
    let twice = sgw.respond(NOW, &asked, released(11, OK));
    assert_eq!(twice, Err(NodeError::Answered));
    sgw.handle_datagram(T3, from, &wire);
    assert_eq!(only(events(&mut sgw)), again(true));
    assert_eq!(only(sent(&mut sgw)), answer);
}

/// A sequence number is unique among the outstanding requests only (§7.6): once a request has
/// its answer, another one can take its number.
#[test]
fn a_new_request_can_take_the_number_of_an_answered_one() {
    let (mut sgw, from) = (node(), address(MME));
    sgw.handle_datagram(NOW, from, &with_sequence(release(22), 1));
    let (first, _) = request(events(&mut sgw));
    sgw.respond(NOW, &first, released(11, OK)).unwrap();
    let wire = with_sequence(release(23), 1);
    sgw.handle_datagram(T3, from, &wire);
    let (second, message) = request(events(&mut sgw));
    assert_eq!(message.header.teid, Some(23));
    let forgotten = sgw.respond(T3, &first, released(11, OK));
    assert_eq!(forgotten, Err(NodeError::Forgotten));
    // The first request expires, and not the second one
    sgw.handle_datagram(KEEP, from, &wire);
    let event = only(events(&mut sgw));
    assert!(matches!(
        event,
        Event::Retransmission {
            answered: false,
            ..
        }
    ));
    assert!(sgw.respond(KEEP, &second, released(12, OK)).is_ok());
}

#[test]
fn a_request_expires_and_can_be_forgotten() {
    let (mut sgw, from) = (node(), address(MME));
    let wire = with_sequence(release(22), 1);
    sgw.handle_datagram(NOW, from, &wire);
    let (first, _) = request(events(&mut sgw));
    sgw.forget(&first);
    sgw.handle_datagram(NOW, from, &wire);
    let (second, _) = request(events(&mut sgw));
    // That of the first one does not touch the second one
    sgw.forget(&first);
    let late = sgw.respond(KEEP, &second, released(11, OK));
    assert_eq!(late, Err(NodeError::Forgotten));
    // One with an answer is kept, and its answer sent again (§7.6)
    sgw.handle_datagram(KEEP, from, &wire);
    let (third, _) = request(events(&mut sgw));
    sgw.respond(KEEP, &third, released(11, OK)).unwrap();
    sgw.forget(&third);
    sgw.handle_datagram(KEEP, from, &wire);
    let event = only(events(&mut sgw));
    assert!(matches!(
        event,
        Event::Retransmission { answered: true, .. }
    ));
}

#[test]
fn a_full_node_forgets_answers_and_then_refuses_requests() {
    let config = NodeConfig {
        capacity: 2,
        ..NodeConfig::new(9)
    };
    let (mut sgw, from) = (Node::new(config), address(MME));
    let mut receive = |sequence, respond| {
        sgw.handle_datagram(NOW, from, &with_sequence(release(22), sequence));
        let heard = events(&mut sgw);
        if respond {
            let (asked, _) = request(heard.clone());
            sgw.respond(NOW, &asked, released(11, OK)).unwrap();
        }
        (heard.len(), sgw.counters().evicted, sgw.counters().refused)
    };
    assert_eq!(receive(1, true), (1, 0, 0));
    assert_eq!(receive(2, false), (1, 0, 0));
    assert_eq!(receive(3, false), (1, 1, 0));
    assert_eq!(receive(4, false), (0, 1, 1));
    // An Echo Request needs no room
    sent(&mut sgw);
    let echo = Message::path(5, EchoRequest::new(4)).encode().unwrap();
    sgw.handle_datagram(NOW, from, &echo);
    assert_eq!(sent(&mut sgw).len(), 1);
}

#[test]
fn a_request_that_does_not_decode_is_rejected() {
    let mut sgw = node();
    let mut wire = with_sequence(release(22), 1);
    wire.pop();
    sgw.handle_datagram(NOW, address(MME), &wire);
    assert!(matches!(only(events(&mut sgw)), Event::Malformed { .. }));
    let answer = only(sent(&mut sgw));
    let answer = Message::decode(&answer).unwrap();
    assert_eq!((answer.header.teid, answer.header.sequence), (Some(0), 1));
    assert_eq!(answer.body.message_type(), 37);
    assert_eq!(answer.cause(), Some(CauseValue::InvalidLength));
    // Too short for a header
    sgw.handle_datagram(NOW, address(MME), &wire[..7]);
    assert!(matches!(only(events(&mut sgw)), Event::Malformed { .. }));
    assert!(sent(&mut sgw).is_empty());
}

#[test]
fn another_version_or_type_is_a_violation() {
    let mut sgw = node();
    let mut check = |wire: &[u8]| {
        sgw.handle_datagram(NOW, address(MME), wire);
        (violation(events(&mut sgw)), sent(&mut sgw).len())
    };
    assert_eq!(check(&[0x32, 1, 0, 0]), (ViolationKind::OtherVersion, 0));
    assert_eq!(check(&[0x68, 1, 0, 0]), (ViolationKind::OtherVersion, 1));
    // The two nodes do not answer each other for ever
    assert_eq!(check(&[0x60, 3, 0, 4]), (ViolationKind::OtherVersion, 0));
    let unknown = [0x40, 250, 0, 4, 0, 0, 1, 0];
    assert_eq!(check(&unknown), (ViolationKind::UnknownMessage, 0));
    let unsupported = [0x40, 3, 0, 4, 0, 0, 1, 0];
    assert_eq!(check(&unsupported), (ViolationKind::UnexpectedResponse, 0));
}

/// The receiver ignores the sequence number of the indication (§5.3). A peer without GTPv2 sends
/// it in the format of GTPv1 (§7.10), from a port of its choice (TS 29.060 §10.1.1.4).
#[test]
fn a_peer_without_the_version_ends_all_requests_to_it() {
    let version_2 = [0x40, 3, 0, 4, 0, 0, 99, 0];
    let version_1 = [0x32, 3, 0, 4, 0, 0, 0, 0, 0, 99, 0, 0];
    let other_port = SocketAddr::new(SGW.into(), 40_000);
    for (from, unsupported) in [
        (address(SGW), &version_2[..]),
        (address(SGW), &version_1),
        (other_port, &version_1),
    ] {
        let mut mme = node();
        let mut ask = |to| mme.request(NOW, address(to), release(31)).unwrap();
        let (first, other, second) = (ask(SGW), ask(PGW), ask(SGW));
        mme.handle_datagram(NOW, from, unsupported);
        let failed = [first, second].map(|request| Event::Failed {
            request,
            to: address(SGW),
            failure: Failure::VersionNotSupported,
        });
        assert_eq!(events(&mut mme), failed);
        assert!(mme.sequence(other).is_some());
    }
}

/// The node answers an Echo Request even if its IEs are wrong (§7.1.2).
#[test]
fn the_node_answers_echo_requests() {
    let mut sgw = node();
    let echo = Message::path(7, EchoRequest::default()).encode().unwrap();
    let truncated = [0x40, 1, 0, 8, 0, 0, 7, 0, 3, 0, 1, 0];
    let answer = Message::path(7, EchoResponse::new(9)).encode().unwrap();
    for wire in [&echo[..], &truncated] {
        sgw.handle_datagram(NOW, address(MME), wire);
        assert_eq!(only(sent(&mut sgw)), answer);
    }
    let config = NodeConfig {
        answer_echoes: false,
        ..NodeConfig::new(9)
    };
    let mut sgw = Node::new(config);
    sgw.handle_datagram(NOW, address(MME), &echo);
    let (asked, _) = request(events(&mut sgw));
    let response = Message::path(0, EchoResponse::new(8));
    sgw.respond(NOW, &asked, response).unwrap();
    assert_eq!(
        Message::decode(&only(sent(&mut sgw))).unwrap().recovery(),
        Some(8)
    );
}

/// TS 23.007 §18: a later counter is a restart, also past 255. An earlier one came late.
#[test]
fn a_later_restart_counter_is_a_restart_of_the_peer() {
    let mut sgw = node();
    let mut restarts = |from, message: OwnedMessage| {
        sgw.handle_datagram(NOW, address(from), &message.encode().unwrap());
        let mut restarts = events(&mut sgw);
        restarts.retain(|event| matches!(event, Event::PeerRestarted { .. }));
        restarts
    };
    for (counter, restarted) in [
        (255, false),
        (255, false),
        (0, true),
        (255, false),
        (128, false),
        (2, true),
    ] {
        let echo = Message::path(1, EchoRequest::new(counter));
        assert_eq!(
            restarts(MME, echo).len(),
            usize::from(restarted),
            "{counter}"
        );
    }
    // The counter of the F-TEID, and not of the source address
    let mut create = CreateSessionRequest::default().with_recovery(3);
    create.set_sender_f_teid_for_control_plane(FTeid::ipv4(InterfaceType::S11MmeGtpC, 11, MME));
    let restarted = Event::PeerRestarted {
        peer: MME.into(),
        recovery: 3,
    };
    assert_eq!(
        only(restarts(PGW, Message::tunnel(0, 1, create))),
        restarted
    );
}

/// §7.6: a command has a sequence number with the first bit set, and the request that it
/// triggers has the same one.
#[test]
fn a_command_ends_with_a_request_or_a_failure_indication() {
    let (mut mme, mut pgw) = (node(), node());
    let command = bare(ModifyBearerCommand::default());
    let failed = mme.request(NOW, address(PGW), command.clone()).unwrap();
    let sequence = mme.sequence(failed).unwrap();
    assert_eq!(sequence & 0x80_0000, 0x80_0000);
    let (asked, _) = request(pass(NOW, (&mut mme, MME), (&mut pgw, PGW)));
    let failure = ModifyBearerFailureIndication::rejected(CauseValue::ContextNotFound);
    assert_eq!(pgw.respond(NOW, &asked, bare(failure)), Ok(None));
    let (id, _) = response(pass(NOW, (&mut pgw, PGW), (&mut mme, MME)));
    assert_eq!(id, failed);

    let accepted = mme.request(NOW, address(PGW), command).unwrap();
    let sequence = mme.sequence(accepted);
    let (asked, _) = request(pass(NOW, (&mut mme, MME), (&mut pgw, PGW)));
    let update = pgw.respond(NOW, &asked, bare(UpdateBearerRequest::default()));
    let update = update.unwrap().expect("a request has a response");
    assert_eq!(pgw.sequence(update), sequence);
    let (triggered, _) = request(pass(NOW, (&mut pgw, PGW), (&mut mme, MME)));
    assert_eq!(
        (triggered.command, mme.poll_timeout()),
        (Some(accepted), None)
    );
    let answer = bare(UpdateBearerResponse::rejected(OK));
    assert_eq!(mme.respond(NOW, &triggered, answer), Ok(None));
    let (id, _) = response(pass(NOW, (&mut mme, MME), (&mut pgw, PGW)));
    assert_eq!((id, pgw.poll_timeout()), (update, None));
}

/// A Context Response that accepts is sent again until its Context Acknowledge (§4.2.5).
#[test]
fn a_context_response_waits_for_its_acknowledge() {
    let (mut new, mut old) = (node(), node());
    let ask = |new: &mut Node, old: &mut Node| {
        let context = bare(ContextRequest::default());
        new.request(NOW, address(PGW), context).unwrap();
        request(pass(NOW, (new, SGW), (old, PGW))).0
    };
    let asked = ask(&mut new, &mut old);
    let accepted = bare(ContextResponse::rejected(OK));
    let answer = old.respond(NOW, &asked, accepted).unwrap();
    let answer = answer.expect("an accepting response has an acknowledge");
    let first = only(sent(&mut old));
    old.handle_timeout(T3);
    assert_eq!(only(sent(&mut old)), first);
    new.handle_datagram(T3, address(PGW), &first);
    let Event::Response {
        acknowledge: Some(received),
        ..
    } = only(events(&mut new))
    else {
        panic!("expected a response to acknowledge")
    };
    let acknowledge = bare(ContextAcknowledge::new(OK));
    assert_eq!(new.respond(T3, &received, acknowledge), Ok(None));
    let (id, _) = response(pass(T3, (&mut new, SGW), (&mut old, PGW)));
    assert_eq!((id, old.poll_timeout()), (answer, None));
    // The same response again, if the acknowledge got lost
    new.handle_datagram(T3, address(PGW), &first);
    assert_eq!(sent(&mut new).len(), 1);
    events(&mut new);

    let asked = ask(&mut new, &mut old);
    let rejected = bare(ContextResponse::rejected(CauseValue::ContextNotFound));
    assert_eq!(old.respond(NOW, &asked, rejected), Ok(None));
    old.handle_timeout(NOW);
    let heard = only(pass(NOW, (&mut old, PGW), (&mut new, SGW)));
    assert!(matches!(
        heard,
        Event::Response {
            acknowledge: None,
            ..
        }
    ));
}

/// §7.6: the response and the request that follows it are always sent together again.
#[test]
fn a_request_can_follow_a_response_in_its_datagram() {
    let (mut mme, mut sgw) = (node(), node());
    let create = bare(CreateSessionRequest::default());
    let created = mme.request(NOW, address(SGW), create).unwrap();
    let asked = only(sent(&mut mme));
    sgw.handle_datagram(NOW, address(MME), &asked);
    let (received, _) = request(events(&mut sgw));
    let accepted = || bare(CreateSessionResponse::rejected(OK));
    let wrong = sgw.respond_with_request(NOW, &received, accepted(), release(1));
    assert_eq!(wrong, Err(NodeError::WrongPiggyback));
    let bearer = bare(CreateBearerRequest::default());
    let bearer = sgw.respond_with_request(NOW, &received, accepted(), bearer);
    let both = only(sent(&mut sgw));
    sgw.handle_datagram(NOW, address(MME), &asked);
    assert_eq!(only(sent(&mut sgw)), both);
    sgw.handle_timeout(T3);
    assert_eq!(only(sent(&mut sgw)), both);
    events(&mut sgw);

    mme.handle_datagram(NOW, address(SGW), &both);
    let mut heard = events(&mut mme);
    let (piggybacked, _) = request(heard.split_off(1));
    assert_eq!(response(heard).0, created);
    // Without an answer, the peer sends both again, and the request is not a new one
    mme.handle_datagram(T3, address(SGW), &both);
    let repeated = Event::Retransmission {
        from: address(SGW),
        sequence: piggybacked.sequence,
        answered: false,
    };
    assert_eq!(events(&mut mme)[1..], [repeated]);
    let answer = bare(CreateBearerResponse::rejected(OK));
    let modify = bare(ModifyBearerRequest::default());
    mme.respond_with_request(NOW, &piggybacked, answer, modify)
        .unwrap();
    let mut heard = pass(NOW, (&mut mme, MME), (&mut sgw, SGW));
    let (modify, _) = request(heard.split_off(1));
    assert_eq!(
        (modify.message_type, response(heard).0),
        (34, bearer.unwrap())
    );

    // Another pair
    let mut pair = Vec::new();
    Message::encode_datagram(&[accepted(), release(1)], &mut pair).unwrap();
    mme.handle_datagram(NOW, address(SGW), &pair);
    let heard = events(&mut mme);
    assert_eq!(
        violation(heard[1..].to_vec()),
        ViolationKind::WrongPiggyback
    );
}

#[test]
fn a_cancelled_request_is_not_sent_again() {
    let mut mme = node();
    let id = mme.request(NOW, address(SGW), release(22)).unwrap();
    assert!(mme.cancel(id) && !mme.cancel(id));
    assert_eq!(mme.poll_timeout(), None);
    let response = mme.request(NOW, address(SGW), released(11, OK));
    assert_eq!(response, Err(NodeError::NotARequest));
}

/// A node that starts again soon is answered anew: its first sequence number is not that of its
/// last start, whose answer the peer still keeps for a retransmission (§7.6). With `std` this
/// holds for a restart counter that stays the same too.
#[test]
fn a_node_that_starts_again_is_not_given_an_answer_of_its_last_start() {
    let mut sgw = node();
    let again = if cfg!(feature = "std") { 9 } else { 10 };
    for recovery in [9, again] {
        let mut mme = Node::new(NodeConfig::new(recovery));
        mme.request(NOW, address(SGW), release(22)).unwrap();
        let (asked, _) = request(pass(NOW, (&mut mme, MME), (&mut sgw, SGW)));
        sgw.respond(NOW, &asked, released(11, OK)).unwrap();
        sent(&mut sgw);
    }
}
