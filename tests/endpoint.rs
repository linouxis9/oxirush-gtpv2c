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
//! Endpoints on the loopback: an MME and an SGW, or an endpoint and a plain socket.

use std::future::{Future, poll_fn};
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use oxirush_gtpv2c::endpoint::*;
use oxirush_gtpv2c::node::*;
use oxirush_gtpv2c::*;
use tokio::net::UdpSocket;
use tokio::task::JoinHandle;
use tokio::time::timeout;

const ANY: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
const OK: CauseValue = CauseValue::RequestAccepted;
const T3: Duration = Duration::from_millis(200);

fn config() -> NodeConfig {
    NodeConfig {
        t3_response: T3,
        n3_requests: 2,
        ..NodeConfig::new(9)
    }
}

async fn endpoint() -> Endpoint {
    Endpoint::bind(ANY, config()).await.unwrap()
}

async fn with_queues(queues: Queues) -> Endpoint {
    Endpoint::bind_with(ANY, config(), queues).await.unwrap()
}

/// A peer without a node, to lose and to repeat datagrams.
struct Peer(UdpSocket);

impl Peer {
    async fn new() -> Self {
        Self(UdpSocket::bind(ANY).await.unwrap())
    }

    fn address(&self) -> SocketAddr {
        self.0.local_addr().unwrap()
    }

    async fn send(&self, octets: &[u8], to: &Endpoint) {
        let to = to.handle().local_addr();
        self.0.send_to(octets, to).await.unwrap();
    }

    async fn receive(&self) -> Vec<u8> {
        let mut buffer = [0; 1500];
        let (length, _) = within(self.0.recv_from(&mut buffer)).await.unwrap();
        buffer[..length].to_vec()
    }

    /// Whether no datagram comes for longer than T3.
    async fn is_quiet(&self) -> bool {
        let mut buffer = [0; 1500];
        let wait = self.0.recv_from(&mut buffer);
        timeout(T3 * 3 / 2, wait).await.is_err()
    }
}

/// The output of `future`, which must come within 10 seconds.
async fn within<F: Future>(future: F) -> F::Output {
    let limit = Duration::from_secs(10);
    timeout(limit, future).await.expect("within 10 seconds")
}

/// Polls a future once.
async fn once<F: Future + Unpin>(future: &mut F) -> Option<F::Output> {
    poll_fn(|context| match pin!(&mut *future).poll(context) {
        Poll::Ready(output) => Poll::Ready(Some(output)),
        Poll::Pending => Poll::Ready(None),
    })
    .await
}

async fn statistics_once(handle: &Handle, condition: impl Fn(&Statistics) -> bool) {
    within(async {
        while !condition(&handle.statistics()) {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    })
    .await;
}

/// A message without its IEs, which the node does not check.
fn bare(body: impl Into<Body<'static>>) -> OwnedMessage {
    Message::tunnel(1, 0, body)
}

fn release(teid: u32) -> OwnedMessage {
    let body = DeleteSessionRequest::default().with_linked_eps_bearer_id(5);
    Message::tunnel(teid, 0, body)
}

fn released() -> OwnedMessage {
    bare(DeleteSessionResponse::new(OK))
}

fn numbered(mut message: OwnedMessage, sequence: u32) -> Vec<u8> {
    message.header.sequence = sequence;
    message.encode().unwrap()
}

fn echo(sequence: u32) -> Vec<u8> {
    let echo = Message::path(sequence, EchoRequest::new(1));
    echo.encode().unwrap()
}

#[tokio::test]
async fn a_request_gets_its_response() {
    let (mme, mut sgw) = (endpoint().await, endpoint().await);
    let (handle, to) = (mme.handle(), sgw.handle().local_addr());
    let (response, ()) = tokio::join!(handle.request(to, release(22)), async {
        let incoming = within(sgw.incoming()).await.unwrap();
        assert_eq!(incoming.request.from, handle.local_addr());
        assert_eq!(incoming.message.header.teid, Some(22));
        assert_eq!(incoming.respond(released()).await, Ok(None));
    });
    assert_eq!(response.unwrap().cause(), Some(OK));
    let counts = mme.handle().statistics();
    assert_eq!((counts.sent, counts.received), (1, 1));
    // The endpoint answers this one itself
    let echo = Message::path(0, EchoRequest::new(1));
    let response = within(mme.handle().request(to, echo)).await.unwrap();
    assert_eq!(response.recovery(), Some(9));
}

/// §7.6: the same octets again, until the response comes.
#[tokio::test]
async fn a_lost_request_is_sent_again() {
    let (mme, peer) = (endpoint().await, Peer::new().await);
    let handle = mme.handle();
    let (response, ()) = tokio::join!(handle.request(peer.address(), release(22)), async {
        let lost = peer.receive().await;
        let again = peer.receive().await;
        assert_eq!(again, lost);
        let sequence = Message::decode(&again).unwrap().header.sequence;
        peer.send(&numbered(released(), sequence), &mme).await;
    });
    assert_eq!(response.unwrap().cause(), Some(OK));
    assert!(peer.is_quiet().await);
}

#[tokio::test]
async fn a_request_without_a_response_ends_after_n3() {
    let (mme, peer) = (endpoint().await, Peer::new().await);
    let response = within(mme.handle().request(peer.address(), release(22))).await;
    assert_eq!(response, Err(EndpointError::Failed(Failure::Timeout)));
    let sent = [
        peer.receive().await,
        peer.receive().await,
        peer.receive().await,
    ];
    assert!(sent[0] == sent[1] && sent[1] == sent[2]);
    assert!(peer.is_quiet().await);
}

#[tokio::test]
async fn a_repeated_request_gets_the_first_answer() {
    let (mut sgw, peer) = (endpoint().await, Peer::new().await);
    let wire = numbered(release(22), 7);
    peer.send(&wire, &sgw).await;
    let incoming = within(sgw.incoming()).await.unwrap();
    incoming.respond(released()).await.unwrap();
    let first = peer.receive().await;
    peer.send(&wire, &sgw).await;
    assert_eq!(peer.receive().await, first);
    let again = Event::Retransmission {
        from: peer.address(),
        sequence: 7,
        answered: true,
    };
    assert_eq!(within(sgw.event()).await, Some(again));
    assert!(timeout(T3, sgw.incoming()).await.is_err());
}

/// §5.5.1: a Create Bearer Request follows the Create Session Response, and a Modify Bearer
/// Request the Create Bearer Response. The first pair gets lost once.
#[tokio::test]
async fn a_request_follows_a_response_in_both_directions() {
    let (mut mme, mut sgw) = (endpoint().await, endpoint().await);
    let relay = Peer::new().await;
    let handle = mme.handle();
    let attach = async {
        let create = bare(CreateSessionRequest::default());
        let created = handle.request(relay.address(), create).await.unwrap();
        assert!(created.body::<CreateSessionResponse>().is_ok());
    };
    let network = async {
        // The relay loses the first pair, and both nodes repeat what they sent
        let (create, mme_address) = {
            let mut buffer = [0; 1500];
            let (length, from) = relay.0.recv_from(&mut buffer).await.unwrap();
            (buffer[..length].to_vec(), from)
        };
        relay.send(&create, &sgw).await;
        let incoming = within(sgw.incoming()).await.unwrap();
        let bearer = incoming.respond_with_request(
            bare(CreateSessionResponse::rejected(OK)),
            bare(CreateBearerRequest::default()),
        );
        let (bearer, ()) = tokio::join!(bearer, async {
            let lost = relay.receive().await;
            assert_eq!(Message::decode_datagram(&lost).len(), 2);
            let mut pair = relay.receive().await;
            while pair != lost {
                pair = relay.receive().await; // The Create Session Request again
            }
            relay.0.send_to(&pair, mme_address).await.unwrap();
            let incoming = within(mme.incoming()).await.unwrap();
            assert!(incoming.message.body::<CreateBearerRequest>().is_ok());
            let modify = incoming.respond_with_request(
                bare(CreateBearerResponse::rejected(OK)),
                bare(ModifyBearerRequest::default()),
            );
            let (modify, ()) = tokio::join!(modify, async {
                let mut answer = relay.receive().await;
                while answer[1] != 96 {
                    answer = relay.receive().await;
                }
                relay.send(&answer, &sgw).await;
                let incoming = within(sgw.incoming()).await.unwrap();
                let modified = numbered(
                    bare(ModifyBearerResponse::new(OK)),
                    incoming.request.sequence,
                );
                relay.0.send_to(&modified, mme_address).await.unwrap();
            });
            assert!(modify.unwrap().body::<ModifyBearerResponse>().is_ok());
        });
        assert!(bearer.unwrap().body::<CreateBearerResponse>().is_ok());
    };
    within(async { tokio::join!(attach, network) }).await;
}

/// Answers the next request in a task of its own, because the answer has a reply.
async fn answer_next(endpoint: &mut Endpoint, answer: OwnedMessage) -> Answered {
    let incoming = within(endpoint.incoming()).await.unwrap();
    Answered(tokio::spawn(incoming.respond(answer)))
}

struct Answered(JoinHandle<Result<Option<OwnedMessage>, EndpointError>>);

impl Answered {
    async fn reply(self) -> Option<OwnedMessage> {
        within(self.0).await.unwrap().unwrap()
    }
}

/// §4.2.5: the reply to a command is a request, or a Failure Indication.
#[tokio::test]
async fn a_command_is_answered_with_a_request() {
    let (mme, mut pgw) = (endpoint().await, endpoint().await);
    let (handle, to) = (mme.handle(), pgw.handle().local_addr());
    let command = || bare(ModifyBearerCommand::default());
    let request = bare(UpdateBearerRequest::default());
    let (update, answered) = tokio::join!(
        handle.exchange(to, command()),
        answer_next(&mut pgw, request)
    );
    let update = update.unwrap();
    assert!(update.message.body::<UpdateBearerRequest>().is_ok());
    let answer = bare(UpdateBearerResponse::rejected(OK));
    assert_eq!(update.respond(answer).await, Ok(None));
    let reply = answered.reply().await.unwrap();
    assert!(reply.body::<UpdateBearerResponse>().is_ok());

    let (rejected, sequence) = tokio::join!(handle.exchange(to, command()), async {
        let incoming = within(pgw.incoming()).await.unwrap();
        let sequence = incoming.request.sequence;
        let cause = CauseValue::ContextNotFound;
        let failure = bare(ModifyBearerFailureIndication::rejected(cause));
        assert_eq!(incoming.respond(failure).await, Ok(None));
        sequence
    });
    let error = rejected.unwrap_err();
    let expected = format!(
        "the peer rejected the message with Modify Bearer Failure Indication (TEID 0x1, \
         sequence {sequence}): Context Not Found"
    );
    assert_eq!(error.to_string(), expected);
}

/// A request that answers a command whose future was dropped comes as any other request.
#[tokio::test]
async fn the_reply_of_a_dropped_command_is_an_incoming_request() {
    let (mut mme, peer) = (endpoint().await, Peer::new().await);
    let handle = mme.handle();
    let command = bare(DeleteBearerCommand::default());
    let mut exchange = Box::pin(handle.exchange(peer.address(), command));
    assert!(once(&mut exchange).await.is_none());
    let sequence = Message::decode(&peer.receive().await).unwrap().header;
    let delete = numbered(bare(DeleteBearerRequest::default()), sequence.sequence);
    peer.send(&delete, &mme).await;
    statistics_once(&handle, |counts| counts.received == 1).await;
    // The task runs once more, after which the reply is in the future
    handle.with(|_, _| ()).await.unwrap();
    drop(exchange);
    let incoming = within(mme.incoming()).await.unwrap();
    assert!(incoming.message.body::<DeleteBearerRequest>().is_ok());
    let answer = bare(DeleteBearerResponse::rejected(OK));
    assert_eq!(incoming.respond(answer).await, Ok(None));
}

/// A Context Response that accepts waits for its Context Acknowledge.
#[tokio::test]
async fn a_context_response_is_acknowledged() {
    let (new, mut old) = (endpoint().await, endpoint().await);
    let (handle, to) = (new.handle(), old.handle().local_addr());
    let ask = || handle.exchange(to, bare(ContextRequest::default()));
    let answer = |cause| bare(ContextResponse::rejected(cause));
    let (response, answered) = tokio::join!(ask(), answer_next(&mut old, answer(OK)));
    let acknowledge = bare(ContextAcknowledge::new(OK));
    let sent = response.unwrap().respond(acknowledge).await;
    assert_eq!(sent, Ok(None));
    let reply = answered.reply().await.unwrap();
    assert!(reply.body::<ContextAcknowledge>().is_ok());

    let cause = CauseValue::ContextNotFound;
    let (response, answered) = tokio::join!(ask(), answer_next(&mut old, answer(cause)));
    assert!(matches!(response, Err(EndpointError::Rejected(m)) if m.cause() == Some(cause)));
    assert_eq!(answered.reply().await, None);
}

#[tokio::test]
async fn a_message_for_another_method_is_not_sent() {
    let mme = endpoint().await;
    let handle = mme.handle();
    let wrong = Some(EndpointError::WrongMethod);
    let command = bare(ModifyBearerCommand::default());
    let context = bare(ContextRequest::default());
    let stop = bare(StopPagingIndication::default());
    for message in [command, context, stop.clone()] {
        assert_eq!(handle.request(ANY, message).await.err(), wrong);
    }
    for message in [release(1), stop] {
        assert_eq!(handle.exchange(ANY, message).await.err(), wrong);
    }
    let response = handle.request(ANY, released()).await;
    assert_eq!(response, Err(EndpointError::Node(NodeError::NotARequest)));
    assert_eq!(handle.statistics().sent, 0);
}

/// Both nodes ask at the same time, with the same sequence number (§7.6).
#[tokio::test(flavor = "multi_thread")]
async fn two_nodes_ask_each_other_at_once() {
    async fn both_sides(mut endpoint: Endpoint, to: SocketAddr) -> Endpoint {
        let handle = endpoint.handle();
        let requests = async {
            for _ in 0..50 {
                let response = handle.request(to, release(1)).await.unwrap();
                assert_eq!(response.cause(), Some(OK));
            }
        };
        let answers = async {
            for _ in 0..50 {
                let incoming = endpoint.incoming().await.unwrap();
                incoming.respond(released()).await.unwrap();
            }
        };
        tokio::join!(requests, answers);
        endpoint
    }
    let (one, two) = (endpoint().await, endpoint().await);
    let addresses = (one.handle().local_addr(), two.handle().local_addr());
    let sides = async { tokio::join!(both_sides(one, addresses.1), both_sides(two, addresses.0)) };
    let (one, _two) = within(sides).await;
    assert_eq!(one.handle().statistics().incoming_dropped, 0);
}

/// §4.2.1.2: the answer goes to the port that the request came from. Two ports of one address
/// can use the same number.
#[tokio::test]
async fn an_answer_goes_to_the_port_of_the_request() {
    let mut sgw = endpoint().await;
    let peers = [Peer::new().await, Peer::new().await];
    for peer in &peers {
        peer.send(&numbered(release(22), 1), &sgw).await;
    }
    for _ in &peers {
        let incoming = within(sgw.incoming()).await.unwrap();
        incoming.respond(released()).await.unwrap();
    }
    for peer in &peers {
        let answer = peer.receive().await;
        assert_eq!(Message::decode(&answer).unwrap().header.sequence, 1);
    }
}

#[tokio::test]
async fn a_response_from_another_port_does_not_end_the_request() {
    let (mut mme, peer, other) = (endpoint().await, Peer::new().await, Peer::new().await);
    let handle = mme.handle();
    let (response, ()) = tokio::join!(handle.request(peer.address(), release(22)), async {
        let request = peer.receive().await;
        let sequence = Message::decode(&request).unwrap().header.sequence;
        let answer = numbered(released(), sequence);
        other.send(&answer, &mme).await;
        let Some(Event::Violation { from, kind, .. }) = within(mme.event()).await else {
            panic!("expected a violation")
        };
        let expected = (other.address(), ViolationKind::UnexpectedResponse);
        assert_eq!((from, kind), expected);
        peer.send(&answer, &mme).await;
    });
    assert!(response.is_ok());
}

#[tokio::test]
async fn close_ends_the_requests_and_frees_the_socket() {
    let queues = Queues {
        requests: 1,
        ..Queues::default()
    };
    let (mut mme, peer) = (with_queues(queues).await, Peer::new().await);
    let handle = mme.handle();
    peer.send(&numbered(release(1), 1), &mme).await;
    let held = within(mme.incoming()).await.unwrap();
    let asking: Vec<_> = (0..3)
        .map(|_| {
            let (handle, to) = (handle.clone(), peer.address());
            tokio::spawn(async move { handle.request(to, release(22)).await })
        })
        .collect();
    peer.receive().await;
    within(mme.close()).await;
    for request in asking {
        let end = within(request).await.unwrap();
        assert_eq!(end, Err(EndpointError::Closed));
    }
    let closed = Err(EndpointError::Closed);
    assert_eq!(held.respond(released()).await, closed);
    assert_eq!(handle.with(|_, _| ()).await, Err(EndpointError::Closed));
    assert!(std::net::UdpSocket::bind(handle.local_addr()).is_ok());
}

/// The end of the endpoint ends a request that waits for a place, also when the place is held by
/// a request that nobody polls. A later request ends at once.
#[tokio::test]
async fn the_end_ends_a_request_without_a_place() {
    let queues = Queues {
        commands: 1,
        requests: 1,
        ..Queues::default()
    };
    let (mme, peer) = (with_queues(queues).await, Peer::new().await);
    let handle = mme.handle();
    let ask = || Box::pin(handle.request(peer.address(), release(22)));
    // This call fills the queue of commands, so the first request holds its place and waits
    let mut fills = Box::pin(handle.with(|_, _| ()));
    let (mut first, mut second) = (ask(), ask());
    assert!(once(&mut fills).await.is_none());
    assert!(once(&mut first).await.is_none());
    assert!(once(&mut second).await.is_none());
    within(mme.close()).await;
    assert_eq!(within(second).await, Err(EndpointError::Closed));
    assert_eq!(within(ask()).await, Err(EndpointError::Closed));
    drop(first);
}

/// A call that waits for room in the queue, and that nobody polls, does not hold up `close`.
#[tokio::test]
async fn close_does_not_wait_for_a_call_that_is_not_polled() {
    let queues = Queues {
        commands: 1,
        ..Queues::default()
    };
    let mme = with_queues(queues).await;
    let handle = mme.handle();
    let mut first = Box::pin(handle.with(|_, _| ()));
    let mut second = Box::pin(handle.with(|_, _| ()));
    assert!(once(&mut first).await.is_none());
    assert!(once(&mut second).await.is_none());
    // The task takes the first call, and its place goes to the second one
    within(first).await.unwrap();
    within(mme.close()).await;
    assert_eq!(within(second).await, Err(EndpointError::Closed));
}

#[tokio::test]
async fn dropping_the_endpoint_ends_its_task() {
    let mme = endpoint().await;
    let handle = mme.handle();
    drop(mme);
    let ended = async { while handle.with(|_, _| ()).await.is_ok() {} };
    within(ended).await;
    let free = async {
        while std::net::UdpSocket::bind(handle.local_addr()).is_err() {
            tokio::task::yield_now().await;
        }
    };
    within(free).await;
}

/// Nobody takes the requests and the events: the endpoint drops them, answers Echo Requests and
/// sends its own request again.
#[tokio::test]
async fn full_queues_do_not_stop_the_endpoint() {
    let queues = Queues {
        incoming: 1,
        events: 1,
        ..Queues::default()
    };
    let (mut sgw, peer) = (with_queues(queues).await, Peer::new().await);
    let handle = sgw.handle();
    let own = Peer::new().await;
    let mut request = Box::pin(handle.request(own.address(), release(22)));
    assert!(once(&mut request).await.is_none());
    let first = own.receive().await;
    for sequence in 1..=3 {
        peer.send(&numbered(release(22), sequence), &sgw).await;
        // A response that nobody waits for is an event
        peer.send(&numbered(released(), sequence), &sgw).await;
    }
    statistics_once(&handle, |counts| {
        (counts.incoming_dropped, counts.events_dropped) == (2, 2)
    })
    .await;
    peer.send(&echo(4), &sgw).await;
    assert_eq!(peer.receive().await[1], 2);
    assert_eq!(own.receive().await, first);

    // A dropped request comes with its next repetition
    let kept = within(sgw.incoming()).await.unwrap();
    assert_eq!(kept.request.sequence, 1);
    peer.send(&numbered(release(22), 3), &sgw).await;
    let again = within(sgw.incoming()).await.unwrap();
    assert_eq!(again.request.sequence, 3);
}

/// Requests with many IEs fill the queue by what they take, and not by their number.
#[tokio::test]
async fn the_queue_of_requests_is_bounded_in_octets() {
    let queues = Queues {
        incoming_octets: 100_000,
        ..Queues::default()
    };
    let (mut sgw, peer) = (with_queues(queues).await, Peer::new().await);
    let bearers = vec![BearerContextToBeModifiedInModifyBearerRequest::new(5); 500];
    let large = ModifyBearerRequest {
        bearer_contexts_to_be_modified: bearers,
        ..Default::default()
    };
    for sequence in 1..=2 {
        peer.send(&numbered(bare(large.clone()), sequence), &sgw)
            .await;
    }
    statistics_once(&sgw.handle(), |counts| counts.incoming_dropped == 1).await;
    // An empty queue takes any request
    for sequence in [1, 2] {
        let incoming = within(sgw.incoming()).await.unwrap();
        assert_eq!(incoming.request.sequence, sequence);
        peer.send(&numbered(bare(large.clone()), 2), &sgw).await;
    }
}

/// A request above the limit waits until another one ends.
#[tokio::test]
async fn the_requests_in_progress_are_bounded() {
    let queues = Queues {
        requests: 1,
        ..Queues::default()
    };
    let (mme, peer) = (with_queues(queues).await, Peer::new().await);
    let handle = mme.handle();
    let one = async || handle.request(peer.address(), release(22)).await;
    let (first, second, ()) = tokio::join!(one(), one(), async {
        for expected in 1..=2 {
            let request = peer.receive().await;
            // The second request is not sent before the first one has its response
            for _ in 0..3 {
                handle.with(|_, _| ()).await.unwrap();
            }
            assert_eq!(handle.statistics().sent, expected);
            let sequence = Message::decode(&request).unwrap().header.sequence;
            peer.send(&numbered(released(), sequence), &mme).await;
        }
    });
    assert!(first.is_ok() && second.is_ok());
}

#[tokio::test]
async fn queues_of_any_size_work() {
    for size in [0, usize::MAX] {
        let queues = Queues {
            commands: size,
            requests: size,
            incoming: size,
            incoming_octets: size,
            events: size,
        };
        let (mut sgw, mme) = (with_queues(queues).await, endpoint().await);
        let (handle, to) = (mme.handle(), sgw.handle().local_addr());
        let (response, ()) = tokio::join!(handle.request(to, release(1)), async {
            let incoming = within(sgw.incoming()).await.unwrap();
            incoming.respond(released()).await.unwrap();
        });
        assert!(response.is_ok());
    }
}

/// The node does not send a request again whose future was dropped. A response that still comes
/// is an event, whether the future was dropped before it or after it.
#[tokio::test]
async fn a_dropped_request_is_not_sent_again() {
    let (mut mme, peer) = (endpoint().await, Peer::new().await);
    let handle = mme.handle();
    for dropped_first in [true, false] {
        let mut request = Box::pin(handle.request(peer.address(), release(22)));
        assert!(once(&mut request).await.is_none());
        let sequence = Message::decode(&peer.receive().await).unwrap().header;
        let answer = numbered(released(), sequence.sequence);
        let before = handle.statistics().received;
        if dropped_first {
            drop(request);
            peer.send(&answer, &mme).await;
        } else {
            peer.send(&answer, &mme).await;
            statistics_once(&handle, |counts| counts.received > before).await;
            handle.with(|_, _| ()).await.unwrap();
            drop(request);
        }
        let Some(Event::Response { message, .. }) = within(mme.event()).await else {
            panic!("expected a response")
        };
        assert_eq!(message.cause(), Some(OK));
    }
    let mut request = Box::pin(handle.request(peer.address(), release(22)));
    assert!(once(&mut request).await.is_none());
    peer.receive().await;
    drop(request);
    assert!(peer.is_quiet().await);
    let waits = handle.with(|node, _| node.poll_timeout()).await.unwrap();
    assert_eq!(waits, None);
}

/// A future that is dropped before the task takes the request.
#[tokio::test]
async fn a_request_that_the_task_has_not_taken_can_be_dropped() {
    let (mme, peer) = (endpoint().await, Peer::new().await);
    let handle = mme.handle();
    let mut request = Box::pin(handle.request(peer.address(), release(22)));
    // The tests have one thread: the task does not run before the next await that waits
    assert!(once(&mut request).await.is_none());
    drop(request);
    assert!(peer.is_quiet().await);
    assert_eq!(handle.statistics().sent, 0);
}

/// A request that nobody answered comes again: its `Incoming` was dropped, its answer was wrong,
/// or the future of its answer was dropped while the queue was full.
#[tokio::test]
async fn an_unanswered_request_comes_again() {
    let queues = Queues {
        commands: 1,
        ..Queues::default()
    };
    let (mut sgw, peer) = (with_queues(queues).await, Peer::new().await);
    let handle = sgw.handle();
    let wire = numbered(release(22), 1);
    let ask = async |sgw: &mut Endpoint| {
        peer.send(&wire, sgw).await;
        within(sgw.incoming()).await.unwrap()
    };
    drop(ask(&mut sgw).await);
    let wrong = bare(ModifyBearerResponse::new(OK));
    let refused = Err(EndpointError::Node(NodeError::WrongResponse));
    assert_eq!(ask(&mut sgw).await.respond(wrong).await, refused);
    let incoming = ask(&mut sgw).await;
    let mut filling = Box::pin(handle.with(|_, _| ()));
    assert!(once(&mut filling).await.is_none());
    let mut answer = Box::pin(incoming.respond(released()));
    assert!(once(&mut answer).await.is_none());
    drop(answer);
    let incoming = ask(&mut sgw).await;
    // The task has this answer once it is in the queue
    let mut answer = Box::pin(incoming.respond(released()));
    within(filling).await.unwrap();
    assert!(once(&mut answer).await.is_none());
    drop(answer);
    assert_eq!(peer.receive().await[1], 37);
    peer.send(&wire, &sgw).await;
    assert_eq!(peer.receive().await[1], 37);
}

#[tokio::test]
async fn an_answer_after_the_time_to_keep_is_refused() {
    let config = NodeConfig {
        keep: Duration::from_millis(10),
        ..config()
    };
    let mut sgw = Endpoint::bind(ANY, config).await.unwrap();
    let peer = Peer::new().await;
    peer.send(&numbered(release(22), 1), &sgw).await;
    let incoming = within(sgw.incoming()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let late = incoming.respond(released()).await;
    assert_eq!(late, Err(EndpointError::Node(NodeError::Forgotten)));
    assert_eq!(sgw.handle().statistics().sent, 0);
}

#[tokio::test]
async fn a_failed_write_is_an_error() {
    let (mut sgw, peer) = (endpoint().await, Peer::new().await);
    let handle = sgw.handle();
    let v6: SocketAddr = "[::1]:2123".parse().unwrap();
    let request = within(handle.request(v6, release(22))).await;
    let Err(EndpointError::Send(error)) = request else {
        panic!("{request:?}")
    };
    assert_eq!((error.to, error.message_type), (v6, Some(36)));
    assert!(error.sequence.is_some());
    let waits = handle.with(|node, _| node.poll_timeout()).await.unwrap();
    assert_eq!(waits, None);

    // An answer that is too long for a datagram of IPv4. The node keeps it
    let wire = numbered(release(22), 7);
    peer.send(&wire, &sgw).await;
    let incoming = within(sgw.incoming()).await.unwrap();
    let mut long = DeleteSessionResponse::new(OK);
    long.raw.push(RawIe::new(255, 0, vec![0; 65_490]));
    let answer = incoming.respond(bare(long)).await;
    let Err(EndpointError::Send(error)) = answer else {
        panic!("{answer:?}")
    };
    assert_eq!((error.to, error.sequence), (peer.address(), Some(7)));
    peer.send(&wire, &sgw).await;
    statistics_once(&handle, |counts| counts.send_errors == 3).await;
}

/// A socket of both families sends to an IPv4 peer, and matches its response.
#[tokio::test]
async fn an_ipv6_endpoint_reaches_an_ipv4_peer() {
    let any: SocketAddr = "[::]:0".parse().unwrap();
    let reaches = |socket: std::net::UdpSocket| {
        let mapped = Ipv4Addr::LOCALHOST.to_ipv6_mapped();
        socket.send_to(&[0], (mapped, 9)).is_ok()
    };
    if !std::net::UdpSocket::bind(any).is_ok_and(reaches) {
        eprintln!("skipped: no IPv6 socket that reaches IPv4");
        return;
    }
    let (mme, sgw) = (Endpoint::bind(any, config()).await, endpoint().await);
    let echo = Message::path(0, EchoRequest::new(1));
    let handle = mme.as_ref().unwrap().handle();
    let response = within(handle.request(sgw.handle().local_addr(), echo)).await;
    assert_eq!(response.unwrap().recovery(), Some(9));
}
