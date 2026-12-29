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
//! A GTPv2-C node without I/O, for an MME, an SGW, a PGW or a test tool.
//!
//! With Tokio, use an [`Endpoint`](crate::endpoint::Endpoint), which runs a node on a UDP socket.
//!
//! You give a [`Node`] the datagrams that arrive and the current time. It gives you the
//! datagrams to send, the events, and the time at which to call it again:
//!
//! ```no_run
//! use std::io::ErrorKind;
//! use std::net::UdpSocket;
//! use std::time::{Duration, Instant};
//!
//! use oxirush_gtpv2c::node::{Event, Node, NodeConfig};
//! use oxirush_gtpv2c::*;
//!
//! // An SGW without resources. It started 7 times
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut node = Node::new(NodeConfig::new(7));
//!     let socket = UdpSocket::bind("10.0.0.2:2123")?;
//!     let clock = Instant::now();
//!     let mut buffer = vec![0; 65_535];
//!     loop {
//!         node.handle_timeout(clock.elapsed());
//!         while let Some(event) = node.poll_event() {
//!             if let Event::Request { request, message } = event
//!                 && let Body::CreateSessionRequest(create) = message.body
//!             {
//!                 let mme = create.sender_f_teid_for_control_plane().map_or(0, |mme| mme.teid);
//!                 let answer = CreateSessionResponse::rejected(CauseValue::NoResourcesAvailable);
//!                 node.respond(clock.elapsed(), &request, Message::tunnel(mme, 0, answer))?;
//!             }
//!         }
//!         while let Some(datagram) = node.poll_transmit() {
//!             // One peer that cannot be reached does not end the loop
//!             if let Err(error) = socket.send_to(&datagram.octets, datagram.to) {
//!                 eprintln!("nothing sent to {}: {error}", datagram.to);
//!             }
//!         }
//!         // Wait for a datagram, or until the next timer. A socket refuses a wait of 0
//!         let wait = node.poll_timeout().map(|at| at.saturating_sub(clock.elapsed()));
//!         socket.set_read_timeout(wait.map(|wait| wait.max(Duration::from_millis(1))))?;
//!         match socket.recv_from(&mut buffer) {
//!             Ok((length, from)) => {
//!                 node.handle_datagram(clock.elapsed(), from, &buffer[..length]);
//!             }
//!             Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
//!             Err(error) => return Err(error.into()),
//!         }
//!     }
//! }
//! ```
//!
//! The current time is a [`Duration`] since a start that you choose. It must not go back.
//! Use one node for each UDP socket.
//!
//! # What the node does
//!
//! - It assigns sequence numbers, retransmits requests, and matches responses (§7.6).
//! - It answers a retransmitted request with the first answer.
//! - It answers Echo Requests (§7.1.2), unless you set [`NodeConfig::answer_echoes`] to `false`.
//! - It rejects a request that does not decode, if the response can have a Cause (§7.7.3).
//! - It answers a message of a later version with a Version Not Supported Indication, and
//!   discards one of an earlier version (§7.7.2).
//! - It ends all requests to a peer that sends a Version Not Supported Indication, also in the
//!   format of GTPv1 (§7.10), with [`Failure::VersionNotSupported`].
//! - It compares the restart counters of its peers (TS 23.007 §18).
//!
//! # What you do
//!
//! - Check a message with [`Message::check`]: the node only decodes it.
//! - Compare the TEID in the header with yours: the node has no sessions.
//! - Send an Echo Request to a peer to find out if it is alive, at most every 60 s
//!   (TS 23.007 §20). [`Event::Failed`] says that the peer did not answer.
//!
//! # Commands, acknowledgements and piggybacked requests
//!
//! | Exchange (§4.2.5, §5.5.1) | How |
//! |---------------------------|-----|
//! | You send a command | [`Event::Response`] is its Failure Indication. A request that answers it is an [`Event::Request`] with [`Received::command`] |
//! | You receive a command | Pass the Failure Indication or the Bearer Request to [`Node::respond`] |
//! | You accept a Context Request | [`Node::respond`] returns the identifier of the Context Response, whose [`Event::Response`] is the Context Acknowledge |
//! | You receive a Context Response | Pass `acknowledge` of [`Event::Response`] to [`Node::respond`] |
//! | You send a request with a response | [`Node::respond_with_request`] |
//! | You receive a request with a response | Two events. If the response rejects your request, do not answer the other one (§7.7.0), and do not call [`Node::forget`]: you would get it again when the peer repeats it |
//!
//! # Forwarded requests
//!
//! An SGSN or MME can forward a request to another one of its pool (§4.2.1.2, §4.2.2.2). The node
//! does not support this:
//!
//! - Do not call [`Node::respond`] for a forwarded request. The response must go to the address
//!   and the port in the message, but the node sends it to the node that forwarded the request.
//! - If a peer forwards your request, the response comes from another address than the one that
//!   you asked. The node does not match it: it is a [`ViolationKind::UnexpectedResponse`], and
//!   your request ends with [`Failure::Timeout`].

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::net::{IpAddr, Ipv4Addr, SocketAddr};
use core::time::Duration;

use crate::message::{
    follows_command, has_reply, is_command, is_initial, request_after, split_message,
};
use crate::table::message_type_info;
use crate::{
    Body, Cause, EchoResponse, Header, Message, OwnedMessage, VersionNotSupportedIndication,
};

/// The UDP port of GTPv2-C.
pub const PORT: u16 = 2123;

/// The first bit of a sequence number, which a command and the messages after it have (§7.6).
const COMMAND: u32 = 1 << 23;

/// The configuration of a [`Node`].
#[derive(Debug, Clone)]
pub struct NodeConfig {
    /// The restart counter of the node, for its Echo Responses. Increase it at each start, and
    /// keep it on disk (TS 23.007 §18).
    pub recovery: u8,
    /// The time to wait for a response before the request is sent again: T3-RESPONSE (§7.6). At
    /// least 1 ms.
    pub t3_response: Duration,
    /// How often a request is sent again: N3-REQUESTS (§7.6).
    pub n3_requests: u8,
    /// Answer incoming Echo Requests automatically, with a Recovery only.
    ///
    /// Set this to `false` to receive each one as an [`Event::Request`], for example to send
    /// the Sending Node Features.
    pub answer_echoes: bool,
    /// How long the node remembers a request of a peer: until your answer, and again after it,
    /// for its retransmissions.
    pub keep: Duration,
    /// How many requests of peers the node remembers.
    ///
    /// If the node is full, it forgets its oldest answers for a new request. If all requests
    /// still wait for your answer, it drops the new one. [`Node::counters`] counts both. The
    /// node also remembers the restart counters of this many peers.
    pub capacity: usize,
}

impl NodeConfig {
    /// Creates a configuration with these defaults:
    ///
    /// | Field | Default |
    /// |-------|---------|
    /// | `t3_response` | 3 s |
    /// | `n3_requests` | 3 |
    /// | `answer_echoes` | `true` |
    /// | `keep` | 24 s |
    /// | `capacity` | 65,536 |
    pub fn new(recovery: u8) -> Self {
        Self {
            recovery,
            t3_response: Duration::from_secs(3),
            n3_requests: 3,
            answer_echoes: true,
            keep: Duration::from_secs(24),
            capacity: 65_536,
        }
    }
}

/// A datagram to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transmit {
    /// The destination. It is an IPv4 address for an IPv4 peer. An IPv6 socket needs the
    /// IPv4-mapped address ([`Ipv4Addr::to_ipv6_mapped`]).
    pub to: SocketAddr,
    /// The octets.
    pub octets: Datagram,
}

/// The octets of a datagram or of a message.
///
/// A clone shares them. They can contain a key, so `Debug` prints only their number.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Datagram(Arc<Vec<u8>>);

impl core::fmt::Debug for Datagram {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "Datagram({} octets)", self.0.len())
    }
}

impl core::ops::Deref for Datagram {
    type Target = Vec<u8>;
    fn deref(&self) -> &Vec<u8> {
        &self.0
    }
}

impl From<Vec<u8>> for Datagram {
    fn from(octets: Vec<u8>) -> Self {
        Self(Arc::new(octets))
    }
}

/// What a node dropped to limit its memory, since it started.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Counters {
    /// Answers that the node forgot before [`NodeConfig::keep`], to make room. If the peer sends
    /// such a request again, you get it again.
    pub evicted: u64,
    /// Requests that the node dropped because too many wait for your answer. The peer sends them
    /// again.
    pub refused: u64,
}

/// Identifies a message of the node that waits for a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestId(pub u64);

/// A message that the node received and that needs an answer. Pass it to [`Node::respond`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Received {
    /// The sender.
    pub from: SocketAddr,
    /// The message type.
    pub message_type: u8,
    /// The sequence number. The response has the same one.
    pub sequence: u32,
    /// The priority in the header, if any. The response has the same one (§12.3.9.3.4).
    pub priority: Option<u8>,
    /// Your command that this request answers, if any. The command has ended.
    pub command: Option<RequestId>,
    /// The number of the message, over all that the node gave out.
    id: u64,
}

/// Why a request of the node ended without a usable response.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Failure {
    /// No response came, although the request was sent again N3-REQUESTS times (§7.6).
    Timeout,
    /// The peer does not support version 2 of GTP-C (§7.1.3, §7.10).
    VersionNotSupported,
    /// The response does not decode (§7.7.1).
    Malformed(crate::Error),
}

impl core::fmt::Display for Failure {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Self::Timeout => write!(f, "no response from the peer (TS 29.274 7.6)"),
            Self::VersionNotSupported => {
                write!(f, "the peer does not support GTPv2-C (TS 29.274 7.1.3)")
            }
            Self::Malformed(error) => write!(f, "the response does not decode: {error}"),
        }
    }
}

/// How a peer broke the protocol ([`Event::Violation`]). The node discards the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ViolationKind {
    /// A response that no request of the node waits for (§7.7.5): its peer, its sequence number
    /// or its type is another one, or the request has ended.
    UnexpectedResponse,
    /// A request with the type and the sequence number of an earlier request, but with other
    /// octets (§7.6). The earlier one still waits for its answer.
    ChangedRetransmission,
    /// A message type that TS 29.274 does not have (§7.7.4).
    UnknownMessage,
    /// A message of another version of GTP (§7.7.2).
    ///
    /// The node answers one of a later version with a Version Not Supported Indication.
    OtherVersion,
    /// A message that cannot follow the first one in its datagram (§5.5.1).
    WrongPiggyback,
}

/// Something that happened, from [`Node::poll_event`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// A request, a command or another initial message of a peer.
    ///
    /// Answer it with [`Node::respond`], unless it is a message without a response, such as a
    /// Stop Paging Indication (§4.2.5).
    Request {
        /// The request to pass to [`Node::respond`].
        request: Received,
        /// The message.
        message: OwnedMessage,
    },
    /// The response to a message of yours.
    Response {
        /// The message of yours.
        request: RequestId,
        /// The response.
        message: OwnedMessage,
        /// A Context Response that accepts: pass this to [`Node::respond`] with the Context
        /// Acknowledge. `None` for any other response.
        acknowledge: Option<Received>,
    },
    /// A message of yours ended without a usable response.
    Failed {
        /// The message of yours.
        request: RequestId,
        /// The peer.
        to: SocketAddr,
        /// The reason.
        failure: Failure,
    },
    /// A peer restarted: a message has a later restart counter than the last one
    /// (TS 23.007 §18). The event of the message follows.
    ///
    /// A request can have a false address. Before you delete sessions, you can confirm the
    /// restart with an Echo Request.
    PeerRestarted {
        /// The address in the F-TEID of the sender, or else the source address.
        peer: IpAddr,
        /// The new restart counter.
        recovery: u8,
    },
    /// A peer sent a request again (§7.6).
    ///
    /// You do not get the request again. If it has an answer, the node sent the answer again.
    Retransmission {
        /// The peer.
        from: SocketAddr,
        /// The sequence number of the request.
        sequence: u32,
        /// Whether the node sent the answer again.
        answered: bool,
    },
    /// A peer broke the protocol.
    Violation {
        /// The peer.
        from: SocketAddr,
        /// What it did.
        kind: ViolationKind,
        /// The message.
        octets: Datagram,
    },
    /// A message does not decode.
    ///
    /// The node answers such a request where the specification has an answer for it (§7.7.3). If
    /// it is a response, its request ends with [`Event::Failed`].
    Malformed {
        /// The peer.
        from: SocketAddr,
        /// The error.
        error: crate::Error,
    },
}

/// Why the node did not send a request or an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum NodeError {
    /// The message is not a request, a command or another initial message.
    NotARequest,
    /// No sequence number is free.
    NoSequence,
    /// The request already has an answer (§7.6).
    Answered,
    /// The node no longer keeps the request: it expired, or you forgot it.
    Forgotten,
    /// The answer has another type than the request needs.
    WrongResponse,
    /// The request cannot follow this response in one datagram (§5.5.1).
    WrongPiggyback,
    /// The message cannot be encoded.
    Encode(crate::Error),
}

impl core::fmt::Display for NodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Self::NotARequest => write!(f, "the message is not a request"),
            Self::NoSequence => write!(f, "no sequence number is free"),
            Self::Answered => write!(f, "the request already has an answer (TS 29.274 7.6)"),
            Self::Forgotten => write!(
                f,
                "the request is no longer waiting for an answer (TS 29.274 7.6)"
            ),
            Self::WrongResponse => write!(f, "the answer is not a response to the request"),
            Self::WrongPiggyback => write!(
                f,
                "the request cannot follow this response in one datagram (TS 29.274 5.5.1)"
            ),
            Self::Encode(error) => write!(f, "the message cannot be encoded: {error}"),
        }
    }
}

impl core::error::Error for NodeError {}

impl From<crate::Error> for NodeError {
    fn from(error: crate::Error) -> Self {
        Self::Encode(error)
    }
}

/// The sequence number, the peer and the type of a message. The type is part of it because
/// both sides choose sequence numbers, and a Context Response has a reply too.
type Key = (u32, SocketAddr, u8);

/// A message of the node that waits for its reply. Its key has the type of the reply.
struct Outstanding {
    id: RequestId,
    message_type: u8,
    octets: Datagram,
    deadline: Duration,
    retries: u8,
}

/// A message of a peer that needs an answer.
struct Incoming {
    id: u64,
    digest: u64,
    answer: Option<Datagram>,
    expires: Duration,
}

/// The first sequence number of a node with the restart counter `recovery`: a random one with
/// `std`, and one from `recovery` without it.
///
/// A peer keeps its last answers by address and sequence number, for a retransmission (§7.6). A
/// node that starts again soon must not get them. Without `std`, the numbers of any two restart
/// counters are at least 32,768 apart.
fn first_sequence(recovery: u8) -> u32 {
    #[cfg(feature = "std")]
    let number = {
        use std::hash::{BuildHasher, RandomState};
        RandomState::new().hash_one(recovery) as u32
    };
    #[cfg(not(feature = "std"))]
    let number = u32::from(recovery) << 15;
    number % COMMAND
}

/// A GTPv2-C node without I/O. See the [module](self).
pub struct Node {
    config: NodeConfig,
    next_sequence: u32,
    next_id: u64,
    outstanding: BTreeMap<Key, Outstanding>,
    deadlines: BTreeSet<(Duration, Key)>,
    ids: BTreeMap<RequestId, Key>,
    incoming: BTreeMap<Key, Incoming>,
    /// The incoming messages by when they expire: those that wait, and those with an answer.
    waiting: BTreeSet<(Duration, Key)>,
    answered: BTreeSet<(Duration, Key)>,
    recoveries: BTreeMap<IpAddr, u8>,
    transmits: VecDeque<Transmit>,
    events: VecDeque<Event>,
    counters: Counters,
}

impl Node {
    /// Creates a node.
    pub fn new(mut config: NodeConfig) -> Self {
        config.t3_response = config.t3_response.max(Duration::from_millis(1));
        Self {
            next_sequence: first_sequence(config.recovery),
            config,
            next_id: 1,
            outstanding: BTreeMap::new(),
            deadlines: BTreeSet::new(),
            ids: BTreeMap::new(),
            incoming: BTreeMap::new(),
            waiting: BTreeSet::new(),
            answered: BTreeSet::new(),
            recoveries: BTreeMap::new(),
            transmits: VecDeque::new(),
            events: VecDeque::new(),
            counters: Counters::default(),
        }
    }

    /// Returns the configuration.
    pub fn config(&self) -> &NodeConfig {
        &self.config
    }

    /// Returns what the node dropped to limit its memory.
    pub fn counters(&self) -> Counters {
        self.counters
    }

    /// Returns the next datagram to send.
    pub fn poll_transmit(&mut self) -> Option<Transmit> {
        self.transmits.pop_front()
    }

    /// Returns the next event.
    pub fn poll_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    /// Returns the time at which to call [`handle_timeout`](Self::handle_timeout), or `None` if
    /// no request waits for a response.
    pub fn poll_timeout(&self) -> Option<Duration> {
        self.deadlines.first().map(|(deadline, _)| *deadline)
    }

    /// Sends the requests again whose time is over, or ends them.
    pub fn handle_timeout(&mut self, now: Duration) {
        self.prune(now);
        while let Some(&(deadline, key)) = self.deadlines.first()
            && deadline <= now
        {
            let request = self.outstanding.get_mut(&key).expect("outstanding");
            if request.retries == 0 {
                self.fail(key, Failure::Timeout);
                continue;
            }
            self.deadlines.pop_first();
            request.retries -= 1;
            request.deadline = now.saturating_add(self.config.t3_response);
            self.deadlines.insert((request.deadline, key));
            let octets = request.octets.clone();
            self.transmits.push_back(Transmit { to: key.1, octets });
        }
    }

    /// Sends a request, a command or another initial message to `to`, usually on [`PORT`].
    ///
    /// The node writes the sequence number, so the one in the header has no effect:
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use oxirush_gtpv2c::node::{Node, NodeConfig};
    /// use oxirush_gtpv2c::*;
    ///
    /// let mut mme = Node::new(NodeConfig::new(5));
    /// let echo = Message::path(0, EchoRequest::new(5));
    /// let id = mme.request(Duration::ZERO, "192.0.2.2:2123".parse()?, echo)?;
    /// assert!(mme.sequence(id).is_some());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// An [`Event::Response`] or an [`Event::Failed`] follows, or for a command an
    /// [`Event::Request`] with [`Received::command`]. The node sends a message without a
    /// response, such as a Stop Paging Indication, once, and no event follows.
    ///
    /// # Errors
    ///
    /// [`NodeError::NotARequest`], [`NodeError::NoSequence`] and [`NodeError::Encode`].
    pub fn request(
        &mut self,
        now: Duration,
        to: SocketAddr,
        message: Message<'_>,
    ) -> Result<RequestId, NodeError> {
        self.send_request(now, to, Encoded::request(message)?)
    }

    /// Numbers an initial message, and sends it.
    pub(crate) fn send_request(
        &mut self,
        now: Duration,
        to: SocketAddr,
        message: Encoded,
    ) -> Result<RequestId, NodeError> {
        let (mut octets, message_type) = (message.octets, message.message_type);
        let sequence = self.free_sequence(message_type)?;
        write_sequence(&mut octets, sequence);
        let octets = Datagram::from(octets);
        let to = canonical(to);
        self.transmits.push_back(Transmit {
            to,
            octets: octets.clone(),
        });
        Ok(self.wait_for_reply(now, to, sequence, message_type, octets))
    }

    /// Returns the sequence number of a request that waits for its response.
    pub fn sequence(&self, request: RequestId) -> Option<u32> {
        self.ids.get(&request).map(|(sequence, ..)| *sequence)
    }

    /// The requests that [`handle_timeout`](Self::handle_timeout) sends again or ends.
    #[cfg(feature = "endpoint")]
    pub(crate) fn due(&self, now: Duration) -> impl Iterator<Item = RequestId> {
        let due = self.deadlines.iter().take_while(move |(at, _)| *at <= now);
        due.map(|(_, key)| self.outstanding[key].id)
    }

    /// Gives up a request. The node does not send it again.
    ///
    /// The peer may still execute it. Returns `false` if the request has already ended.
    pub fn cancel(&mut self, request: RequestId) -> bool {
        let key = self.ids.get(&request).copied();
        key.and_then(|key| self.take(key)).is_some()
    }

    /// Answers a request, a command or a Context Response.
    ///
    /// The node writes the sequence number, and the priority of the request if `message` has
    /// none. It keeps the answer and sends it again if the peer sends the request again.
    ///
    /// Two answers have a reply themselves (§4.2.5): a Bearer Request that answers a command, and
    /// a Context Response that accepts. For them this returns an identifier, whose
    /// [`Event::Response`] or [`Event::Failed`] follows.
    ///
    /// # Errors
    ///
    /// - [`NodeError::WrongResponse`]: the message is not the response of the request.
    /// - [`NodeError::Answered`] and [`NodeError::Forgotten`]: the request no longer waits.
    /// - [`NodeError::Encode`]: the message cannot be encoded.
    pub fn respond(
        &mut self,
        now: Duration,
        request: &Received,
        message: Message<'_>,
    ) -> Result<Option<RequestId>, NodeError> {
        self.send_answer(now, request, Encoded::answer(request, message, None)?)
    }

    /// Answers a request, and sends a request of yours in the same datagram (§5.5.1).
    ///
    /// This is a Create Bearer Request after a Create Session Response, or a Modify Bearer
    /// Request after a Create Bearer Response. The returned identifier is that of `next`.
    ///
    /// # Errors
    ///
    /// Those of [`respond`](Self::respond), [`NodeError::NoSequence`], and
    /// [`NodeError::WrongPiggyback`] if `next` cannot follow this response.
    pub fn respond_with_request(
        &mut self,
        now: Duration,
        request: &Received,
        response: Message<'_>,
        next: Message<'_>,
    ) -> Result<RequestId, NodeError> {
        let both = Encoded::answer(request, response, Some(next))?;
        let id = self.send_answer(now, request, both)?;
        Ok(id.expect("a request that follows a response has a reply"))
    }

    /// Sends the answer of a request that waits, and keeps it. Returns the identifier of the
    /// message in it that has a reply.
    pub(crate) fn send_answer(
        &mut self,
        now: Duration,
        request: &Received,
        answer: Encoded,
    ) -> Result<Option<RequestId>, NodeError> {
        self.prune(now);
        let key = request.key();
        match self.incoming.get(&key) {
            Some(kept) if kept.id == request.id && kept.answer.is_some() => {
                return Err(NodeError::Answered);
            }
            Some(kept) if kept.id == request.id => {}
            _ => return Err(NodeError::Forgotten),
        }
        let mut octets = answer.octets;
        let awaited = match answer.next {
            Some((at, message_type)) => {
                let sequence = self.free_sequence(message_type)?;
                write_sequence(&mut octets[at..], sequence);
                Some((sequence, message_type))
            }
            None => (answer.replied).then_some((request.sequence, answer.message_type)),
        };
        // The two messages are always sent together again (§7.6)
        let octets = Datagram::from(octets);
        if let Some(kept) = self.incoming.get_mut(&key) {
            self.waiting.remove(&(kept.expires, key));
            kept.expires = now.saturating_add(self.config.keep);
            self.answered.insert((kept.expires, key));
            kept.answer = Some(octets.clone());
        }
        let to = request.from;
        self.transmits.push_back(Transmit {
            to,
            octets: octets.clone(),
        });
        Ok(awaited.map(|(sequence, message_type)| {
            self.wait_for_reply(now, to, sequence, message_type, octets)
        }))
    }

    /// Forgets a request that you do not answer.
    ///
    /// If the peer sends it again, you get it again. This has no effect on a request that has an
    /// answer.
    pub fn forget(&mut self, request: &Received) {
        let key = request.key();
        if self
            .incoming
            .get(&key)
            .is_some_and(|kept| kept.id == request.id && kept.answer.is_none())
        {
            self.remove_incoming(key);
        }
    }

    /// Processes a datagram from `from`.
    ///
    /// Call [`poll_event`](Self::poll_event) and [`poll_transmit`](Self::poll_transmit) afterwards.
    pub fn handle_datagram(&mut self, now: Duration, from: SocketAddr, octets: &[u8]) {
        let from = canonical(from);
        self.prune(now);
        if octets.len() >= 8 && matches!(octets[0] >> 5, 1 | 2) && octets[1] == 3 {
            return self.version_not_supported(from, octets);
        }
        if let Some(version) = octets.first().map(|octet| octet >> 5)
            && version != 2
        {
            self.violation(from, ViolationKind::OtherVersion, octets);
            // Not a Version Not Supported Indication, so that two nodes do not answer each other
            if version > 2 && octets.get(1).is_some_and(|message_type| *message_type != 3) {
                self.send(
                    from,
                    Message::path(0, VersionNotSupportedIndication::default()),
                );
            }
            return;
        }
        let Some((first, rest)) = split_message(octets) else {
            return self.handle_message(now, from, octets, None);
        };
        self.handle_message(now, from, first, None);
        let follows = request_after(first[1]).is_some_and(|next| rest.get(1) == Some(&next));
        match follows && rest[0] >> 5 == 2 && split_message(rest).is_none() {
            true => self.handle_message(now, from, rest, Some(first[1])),
            false => self.violation(from, ViolationKind::WrongPiggyback, rest),
        }
    }

    /// Processes one message, which follows a response of type `carrier` in its datagram if
    /// that is not `None`.
    fn handle_message(
        &mut self,
        now: Duration,
        from: SocketAddr,
        octets: &[u8],
        carrier: Option<u8>,
    ) {
        let Some((header, message_type, _)) = Header::decode(octets) else {
            let octets = octets.len();
            let error = crate::Error::TooShort { octets };
            return self.events.push_back(Event::Malformed { from, error });
        };
        if message_type_info(message_type).is_none() {
            return self.violation(from, ViolationKind::UnknownMessage, octets);
        }
        let key = (header.sequence, from, message_type);
        let digest = digest(octets);
        if self.is_held(key, digest, octets) {
            return;
        }
        let answers = self.replied(key);
        if answers.is_none() && !is_initial(message_type) {
            return self.violation(from, ViolationKind::UnexpectedResponse, octets);
        }
        let echo = message_type == 1 && self.config.answer_echoes;
        // Before the message ends a request of the node: the peer sends it again
        if has_reply(message_type) && !echo && !self.make_room() {
            self.counters.refused += 1;
            return;
        }
        let message = match OwnedMessage::decode_after(octets, carrier) {
            Ok(message) => message,
            Err(error) => {
                if let Some(answers) = answers {
                    self.fail(answers, Failure::Malformed(error.clone()));
                }
                self.reject(from, header.sequence, message_type, error.answer());
                return self.events.push_back(Event::Malformed { from, error });
            }
        };
        let answers = answers.and_then(|answers| self.take(answers));
        self.compare_recovery(from.ip(), &message);
        if echo {
            return self.reject(from, header.sequence, message_type, None);
        }
        let id = self.next_id();
        let received = Received {
            from,
            message_type,
            sequence: header.sequence,
            priority: header.priority,
            command: answers.filter(|_| is_initial(message_type)),
            id,
        };
        let acknowledge = expects_reply(&message);
        if acknowledge {
            let expires = now.saturating_add(self.config.keep);
            self.waiting.insert((expires, key));
            let kept = Incoming {
                id,
                digest,
                answer: None,
                expires,
            };
            self.incoming.insert(key, kept);
        }
        self.events.push_back(match answers {
            Some(request) if !is_initial(message_type) => Event::Response {
                request,
                message,
                acknowledge: acknowledge.then_some(received),
            },
            _ => Event::Request {
                request: received,
                message,
            },
        });
    }

    /// Whether the node has a message of this key already: a retransmission, which it answers
    /// again, or one of other octets, which it discards while the first one waits.
    ///
    /// A new request with the number of an answered one is not held: the number is unique among
    /// the outstanding messages only (§7.6).
    fn is_held(&mut self, key: Key, digest: u64, octets: &[u8]) -> bool {
        let Some(kept) = self.incoming.get(&key) else {
            return false;
        };
        let (sequence, from, _) = key;
        let answer = kept.answer.clone();
        if kept.digest == digest {
            self.events.push_back(Event::Retransmission {
                from,
                sequence,
                answered: answer.is_some(),
            });
            let again = answer.map(|octets| Transmit { to: from, octets });
            self.transmits.extend(again);
        } else if answer.is_none() {
            self.violation(from, ViolationKind::ChangedRetransmission, octets);
        } else {
            self.remove_incoming(key);
            return false;
        }
        true
    }

    /// The message of the node that a received message answers: one that waits for this type,
    /// or a command that a request answers.
    fn replied(&self, key: Key) -> Option<Key> {
        if self.outstanding.contains_key(&key) {
            return Some(key);
        }
        let (sequence, from, message_type) = key;
        let mut same = self
            .outstanding
            .range((sequence, from, 0)..=(sequence, from, u8::MAX));
        same.find(|(_, sent)| follows_command(message_type) && is_command(sent.message_type))
            .map(|(key, _)| *key)
    }

    /// Ends the requests to `from`, whatever the sequence number of the indication (§5.3). One
    /// in the format of GTPv1 can come from any port of the peer (TS 29.060 §10.1.1.4).
    fn version_not_supported(&mut self, from: SocketAddr, octets: &[u8]) {
        let any_port = octets[0] >> 5 == 1;
        let keys: Vec<Key> = self
            .outstanding
            .keys()
            .filter(|(_, to, _)| *to == from || any_port && to.ip() == from.ip())
            .copied()
            .collect();
        if keys.is_empty() {
            self.violation(from, ViolationKind::UnexpectedResponse, octets);
        }
        for key in keys {
            self.fail(key, Failure::VersionNotSupported);
        }
    }

    /// Answers a request that does not decode with `cause`, or an Echo Request (§7.1.2).
    fn reject(&mut self, to: SocketAddr, sequence: u32, message_type: u8, cause: Option<Cause>) {
        if message_type == 1 {
            let answer = EchoResponse::new(self.config.recovery);
            self.send(to, Message::path(sequence, answer));
        } else if let Some(cause) = cause
            && let Some(body) = Body::rejected(message_type + 1, cause)
        {
            self.send(to, Message::tunnel(0, sequence, body));
        }
    }

    /// Compares the restart counter of a message with the last one of its sender. An advance of
    /// up to 127 is a restart. Any other difference is an old message that came late.
    fn compare_recovery(&mut self, from: IpAddr, message: &Message<'_>) {
        let Some(recovery) = message.recovery() else {
            return;
        };
        let sender = message.body.sender().and_then(|sender| match from {
            IpAddr::V4(_) => sender.ipv4.map(IpAddr::V4),
            IpAddr::V6(_) => sender.ipv6.map(IpAddr::V6),
        });
        let peer = sender.unwrap_or(from);
        let full = self.recoveries.len() >= self.config.capacity;
        match self.recoveries.get_mut(&peer) {
            Some(last) if (1..=127).contains(&recovery.wrapping_sub(*last)) => {
                *last = recovery;
                self.events
                    .push_back(Event::PeerRestarted { peer, recovery });
            }
            None if !full => {
                self.recoveries.insert(peer, recovery);
            }
            _ => {}
        }
    }

    /// The next sequence number that no message of the node has. That of a command has its
    /// first bit set (§7.6).
    fn free_sequence(&mut self, message_type: u8) -> Result<u32, NodeError> {
        let command = u32::from(is_command(message_type)) * COMMAND;
        let lowest = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
        for _ in 0..COMMAND {
            let sequence = self.next_sequence | command;
            self.next_sequence = (self.next_sequence + 1) % COMMAND;
            let mut from = self.outstanding.range((sequence, lowest, 0)..);
            if from.next().is_none_or(|((used, ..), _)| *used != sequence) {
                return Ok(sequence);
            }
        }
        Err(NodeError::NoSequence)
    }

    fn next_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// Keeps a sent message until its reply, if it has one.
    fn wait_for_reply(
        &mut self,
        now: Duration,
        to: SocketAddr,
        sequence: u32,
        message_type: u8,
        octets: Datagram,
    ) -> RequestId {
        let id = RequestId(self.next_id());
        if has_reply(message_type) {
            let key = (sequence, to, message_type + 1);
            let deadline = now.saturating_add(self.config.t3_response);
            // The peer took the number of its command or Context Request again, before it
            // answered the message that this one replaces
            self.fail(key, Failure::Timeout);
            self.ids.insert(id, key);
            self.deadlines.insert((deadline, key));
            let sent = Outstanding {
                id,
                message_type,
                octets,
                deadline,
                retries: self.config.n3_requests,
            };
            self.outstanding.insert(key, sent);
        }
        id
    }

    /// Sends a message of the node's own, which always encodes.
    fn send(&mut self, to: SocketAddr, message: OwnedMessage) {
        if let Ok(octets) = message.encode() {
            let octets = Datagram::from(octets);
            self.transmits.push_back(Transmit { to, octets });
        }
    }

    fn violation(&mut self, from: SocketAddr, kind: ViolationKind, octets: &[u8]) {
        let octets = Datagram::from(octets.to_vec());
        self.events
            .push_back(Event::Violation { from, kind, octets });
    }

    /// Removes an outstanding message.
    fn take(&mut self, key: Key) -> Option<RequestId> {
        let sent = self.outstanding.remove(&key)?;
        self.deadlines.remove(&(sent.deadline, key));
        self.ids.remove(&sent.id);
        Some(sent.id)
    }

    fn fail(&mut self, key: Key, failure: Failure) {
        if let Some(request) = self.take(key) {
            let to = key.1;
            self.events.push_back(Event::Failed {
                request,
                to,
                failure,
            });
        }
    }

    fn remove_incoming(&mut self, key: Key) {
        if let Some(kept) = self.incoming.remove(&key) {
            self.waiting.remove(&(kept.expires, key));
            self.answered.remove(&(kept.expires, key));
        }
    }

    /// Forgets the incoming messages that expired.
    fn prune(&mut self, now: Duration) {
        let first = |set: &BTreeSet<(Duration, Key)>| {
            let oldest = set.first().copied();
            oldest.filter(|(expires, _)| *expires <= now)
        };
        while let Some((_, key)) = first(&self.waiting).or_else(|| first(&self.answered)) {
            self.remove_incoming(key);
        }
    }

    /// Makes room for one more incoming message: the oldest answers go. `false` if all wait for
    /// their answer.
    fn make_room(&mut self) -> bool {
        while self.incoming.len() >= self.config.capacity.max(1) {
            let Some(&(_, key)) = self.answered.first() else {
                return false;
            };
            self.remove_incoming(key);
            self.counters.evicted += 1;
        }
        true
    }
}

impl Received {
    fn key(&self) -> Key {
        (self.sequence, self.from, self.message_type)
    }
}

/// An encoded message to send. The node writes the sequence number of a request.
#[derive(Debug)]
pub(crate) struct Encoded {
    octets: Vec<u8>,
    message_type: u8,
    /// Whether the message has a reply.
    pub(crate) replied: bool,
    /// Where the request that follows an answer begins, and its type.
    next: Option<(usize, u8)>,
}

impl Encoded {
    /// Encodes an initial message.
    pub(crate) fn request(mut message: Message<'_>) -> Result<Self, NodeError> {
        let message_type = message.body.message_type();
        if !is_initial(message_type) {
            return Err(NodeError::NotARequest);
        }
        message.header.sequence = 0;
        Ok(Self {
            octets: message.encode()?,
            message_type,
            replied: has_reply(message_type),
            next: None,
        })
    }

    /// Whether the reply of the message can need an answer (§4.2.5): that of a command is a
    /// request, and that of a Context Request has an acknowledge.
    #[cfg(feature = "endpoint")]
    pub(crate) fn begins_exchange(&self) -> bool {
        is_command(self.message_type) || self.replied && has_reply(self.message_type + 1)
    }

    /// Encodes the answer of `request`, and the request `next` after it (§5.5.1).
    pub(crate) fn answer(
        request: &Received,
        mut message: Message<'_>,
        next: Option<Message<'_>>,
    ) -> Result<Self, NodeError> {
        let (asked, message_type) = (request.message_type, message.body.message_type());
        let replies = has_reply(asked) && message_type == asked + 1;
        if !replies && !(is_command(asked) && follows_command(message_type)) {
            return Err(NodeError::WrongResponse);
        }
        message.header.sequence = request.sequence;
        if message.header.teid.is_some() {
            message.header.priority = message.header.priority.or(request.priority);
        }
        let mut answer = Self {
            octets: Vec::new(),
            message_type,
            replied: expects_reply(&message),
            next: None,
        };
        let Some(mut next) = next else {
            message.encode_into(&mut answer.octets)?;
            return Ok(answer);
        };
        let follows = next.body.message_type();
        if request_after(message_type) != Some(follows) {
            return Err(NodeError::WrongPiggyback);
        }
        next.header.sequence = 0;
        message.header.piggybacked = true;
        message.encode_into(&mut answer.octets)?;
        answer.next = Some((answer.octets.len(), follows));
        next.header.piggybacked = false;
        next.encode_into(&mut answer.octets)?;
        Ok(answer)
    }
}

/// Writes the sequence number of an encoded message. It comes after the TEID, if there is one.
fn write_sequence(message: &mut [u8], sequence: u32) {
    let at = if message[0] & 0x08 == 0 { 4 } else { 8 };
    message[at..at + 3].copy_from_slice(&sequence.to_be_bytes()[1..]);
}

/// Whether the receiver of a message sends a reply. A Context Response that rejects has none
/// (§4.2.5).
fn expects_reply(message: &Message<'_>) -> bool {
    let message_type = message.body.message_type();
    let rejects = || message.cause().is_some_and(|cause| cause.rejects());
    has_reply(message_type) && (is_initial(message_type) || !rejects())
}

/// Turns an IPv4-mapped IPv6 address, as a socket for both families returns it, into its IPv4
/// address.
fn canonical(address: SocketAddr) -> SocketAddr {
    SocketAddr::new(address.ip().to_canonical(), address.port())
}

/// A hash that tells a retransmission from another request, without a key. Requests of one
/// length that differ in eight aligned octets have different hashes.
fn digest(octets: &[u8]) -> u64 {
    let seed = octets.len() as u64;
    octets.chunks(8).fold(seed, |hash, chunk| {
        let mut word = [0; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        let mixed = (hash ^ u64::from_le_bytes(word)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        mixed ^ (mixed >> 32)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DeleteBearerCommand, EchoRequest};

    /// Once the numbers wrap, the node gives none that waits for a response, whatever the peer.
    #[test]
    fn a_sequence_number_in_use_is_not_given_again_once_the_numbers_wrap() {
        let mut node = Node::new(NodeConfig::new(1));
        let request = |node: &mut Node, host, message| {
            let to = SocketAddr::new(Ipv4Addr::new(192, 0, 2, host).into(), PORT);
            let id = node.request(Duration::ZERO, to, message).unwrap();
            node.sequence(id)
        };
        let echo = || Message::path(0, EchoRequest::new(1));
        node.next_sequence = 1;
        assert_eq!(request(&mut node, 1, echo()), Some(1));
        node.next_sequence = COMMAND - 1;
        assert_eq!(request(&mut node, 2, echo()), Some(COMMAND - 1));
        assert_eq!(request(&mut node, 2, echo()), Some(0));
        assert_eq!(request(&mut node, 2, echo()), Some(2));
        node.next_sequence = 1;
        // A command has its own numbers
        let command = Message::tunnel(1, 0, DeleteBearerCommand::default());
        assert_eq!(request(&mut node, 2, command), Some(COMMAND | 1));
    }
}
