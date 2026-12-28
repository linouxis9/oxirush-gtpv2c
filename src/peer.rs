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

//! Transactions for Echo, Create Session, Modify Bearer and Delete Session (§§4.2, 5.5, 7.1 and 7.6).
//!
//! Use one [`Peer`] for each local IP address and UDP port. The caller owns the socket,
//! chooses sequence numbers, checks procedure conditions and assigns TEIDs. Pass monotonic
//! times from one clock. Send each returned [`Datagram`] immediately, from its source to
//! its destination. Copy its octets if a queue must keep them.
//!
//! The module handles one ordinary request or response per datagram. Handle commands,
//! piggybacked messages and version negotiation separately. See [`Message::decode_datagram`].
//!
//! The application initiates each [`Peer::echo`] and supplies the Echo Response to
//! [`Peer::reply`]. An Echo Request with an erroneous or missing IE still needs an
//! Echo Response without a Cause (§7.1.2). Use [`EchoPath`] to track the remote
//! counter and path failures. A response with a missing Recovery reports the
//! error in [`Event::Reply`].

use alloc::collections::{BTreeMap, BTreeSet, VecDeque, btree_map::Entry};
use alloc::vec::Vec;
use core::fmt;
use core::net::{IpAddr, SocketAddr};
use core::time::Duration;

use crate::{Body, CauseValue, Deviation, FTeid, Header, Message};

const PORT: u16 = 2123;
const COMMAND: u32 = 1 << 23;

/// Timer and table limits for one local endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// Time to wait for each response, including after the last retry.
    pub t3_response: Duration,
    /// Number of retries, excluding the initial transmission.
    pub n3_requests: u8,
    /// Retain the request and its eventual reply for this long from the first receipt.
    /// Allow for application processing and the other endpoint's entire retry period.
    pub remember_for: Duration,
    /// Maximum number of requests awaiting a response.
    pub max_outstanding: usize,
    /// Maximum number of received requests, including those already answered.
    pub max_incoming: usize,
}

/// A datagram ready to send. Its octets borrow the transaction table.
#[derive(Clone, Copy)]
pub struct Datagram<'a> {
    /// Local IP address and UDP port.
    pub source: SocketAddr,
    /// Remote IP address and UDP port.
    pub destination: SocketAddr,
    /// Complete UDP payload.
    pub octets: &'a [u8],
}

impl fmt::Debug for Datagram<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Datagram")
            .field("source", &self.source)
            .field("destination", &self.destination)
            .field("length", &self.octets.len())
            .finish()
    }
}

/// Identifies a received request until its reply or expiry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestId {
    local: SocketAddr,
    remote: SocketAddr,
    sequence: u32,
    serial: u64,
}

impl RequestId {
    /// The sequence number to put in the response.
    pub fn sequence(self) -> u32 {
        self.sequence
    }
}

/// The outcome of [`Peer::receive`].
#[derive(Debug)]
pub enum Event<'peer, 'wire> {
    /// A new request. Inspect [`Message::check`] or [`crate::Error::answer`] before replying.
    Request {
        /// Pass this to [`Peer::reply`].
        id: RequestId,
        /// A decoded request or a framing error after a complete header.
        message: Result<Message<'wire>, crate::Error>,
    },
    /// A matching response ended the transaction. Check the deviations before using the IEs.
    Reply {
        /// The received response, including any rejection.
        message: Message<'wire>,
        /// All deviations from [`Message::check`], including ignorable ones.
        deviations: Vec<Deviation>,
    },
    /// A matching response could not be used. Retries stopped (§7.7.1).
    Failed {
        /// The original request's sequence number.
        sequence: u32,
        /// Why the response could not be used.
        error: Error,
    },
    /// An identical request arrived while the application was preparing the reply.
    Duplicate,
    /// Resend this cached reply to an identical request.
    Replay(Datagram<'peer>),
    /// A lower version, unsolicited response or message outside these procedures.
    Ignored,
}

/// One T3-RESPONSE timer expired.
#[derive(Debug)]
pub enum Timeout<'a> {
    /// Send the same datagram again.
    Retry(Datagram<'a>),
    /// All attempts failed. Report the failure to the application.
    Expired {
        /// The original request's message type (Table 6.1-1).
        request_type: u8,
        /// The original request's sequence number.
        sequence: u32,
        /// The original request's destination.
        destination: SocketAddr,
    },
}

/// A transaction or configuration error.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A timer is zero or an endpoint has no concrete address or port.
    Configuration,
    /// The IP address family differs from the destination or sender F-TEID.
    AddressFamily,
    /// A higher GTP version. The caller should send a Version Not Supported Indication.
    Version(u8),
    /// A message outside this module's scope.
    Unsupported,
    /// The path belongs to another local endpoint.
    WrongPath,
    /// Wait this long before starting another Echo Request on the path.
    EchoTooSoon(Duration),
    /// The request table has reached its configured limit.
    Full,
    /// A different request already uses this sequence number.
    SequenceInUse,
    /// A TEID is absent, unexpectedly zero or inconsistent with the transaction.
    WrongTeid,
    /// The response type or sequence differs from what the request requires.
    WrongReply,
    /// The request expired, belongs to another endpoint or has already been answered.
    UnknownRequest,
    /// [`Message::check`] found a deviation in an outgoing message.
    Invalid(Deviation),
    /// An encoding or decoding error.
    Codec(crate::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuration => f.write_str("expected a concrete endpoint and nonzero timers"),
            Self::AddressFamily => f.write_str("IP address families do not match"),
            Self::Version(v) => write!(f, "unsupported GTP version {v}"),
            Self::Unsupported => f.write_str(
                "expected one Echo, Create Session, Modify Bearer or Delete Session message",
            ),
            Self::WrongPath => f.write_str("the Echo path belongs to another endpoint"),
            Self::EchoTooSoon(wait) => write!(
                f,
                "wait {wait:?} before starting a new Echo Request on this path"
            ),
            Self::Full => f.write_str("transaction table is full"),
            Self::SequenceInUse => f.write_str("sequence number is in use"),
            Self::WrongTeid => f.write_str("TEID does not match the transaction"),
            Self::WrongReply => f.write_str("response type or sequence does not match the request"),
            Self::UnknownRequest => f.write_str("no such unanswered request"),
            Self::Invalid(deviation) => deviation.fmt(f),
            Self::Codec(error) => error.fmt(f),
        }
    }
}

impl core::error::Error for Error {}

/// How a received Recovery IE compares with the last one from this peer
/// (TS 23.007 §18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryStatus {
    /// This is the first counter for the peer.
    First,
    /// The peer reported the same counter again.
    Unchanged,
    /// The counter advanced, including a wrap from 255 to 0.
    Restarted,
    /// The message arrived late. The stored counter remains in force.
    Older,
    /// The counters differ by half their range. Keep the previous value.
    Ambiguous,
}

/// Caller-owned state for one control-plane path. Keep it across probes
/// and share it with the code that handles responses and timer expiries.
/// A change of counter never opens or deletes a session.
#[derive(Debug)]
pub struct EchoPath {
    local: SocketAddr,
    remote: IpAddr,
    last_echo: Option<Duration>,
    recovery: Option<u8>,
    missed: u16,
    n3_requests: u8,
}

impl EchoPath {
    /// The last accepted restart counter, if the peer has reported one.
    pub fn recovery(&self) -> Option<u8> {
        self.recovery
    }

    /// Record a received message after checking its origin and transaction.
    /// For an Echo, `peer` is the source IP. For other GTP-C messages use
    /// the sender's control-plane address if indicated (TS 23.007 §18).
    ///
    /// An Echo Response resets the failure count even if it lacks Recovery.
    /// A message without Recovery or from another peer returns `None`.
    /// If policy requires confirmation of a restart suggested by a request,
    /// wait for that confirmation before recording its counter.
    ///
    /// This implementation treats an advance of 1 to 127 as newer and
    /// reports a difference of 128 as ambiguous.
    pub fn observe(&mut self, peer: IpAddr, message: &Message<'_>) -> Option<RecoveryStatus> {
        use RecoveryStatus::*;
        if peer != self.remote {
            return None;
        }
        if matches!(message.body, Body::EchoResponse(_)) {
            self.missed = 0;
        }
        let current = message.recovery()?;
        let status = match self.recovery.map(|old| current.wrapping_sub(old)) {
            None => First,
            Some(0) => Unchanged,
            Some(1..=127) => Restarted,
            Some(128) => return Some(Ambiguous),
            Some(_) => return Some(Older),
        };
        self.recovery = Some(current);
        Some(status)
    }

    /// Record each [`Peer::poll_timeout`] result from this node once.
    /// Only an Echo timeout for this peer IP counts, including a retry.
    pub fn observe_timeout(&mut self, timeout: &Timeout<'_>) {
        let destination = match timeout {
            Timeout::Retry(tx) if tx.octets.get(1) == Some(&1) => tx.destination,
            Timeout::Expired {
                request_type: 1,
                destination,
                ..
            } => *destination,
            _ => return,
        };
        if destination.ip() == self.remote {
            self.missed = self.missed.saturating_add(1);
        }
    }

    /// More than N3-REQUESTS Echo timers have expired since the last
    /// Echo Response (TS 23.007 §20.2.1).
    pub fn is_down(&self) -> bool {
        self.missed > u16::from(self.n3_requests)
    }
}

struct Sent {
    destination: SocketAddr,
    request_type: u8,
    local_teid: Option<u32>,
    octets: Vec<u8>,
    deadline: Duration,
    retries: u8,
}

type IncomingKey = (SocketAddr, u32);

struct Incoming {
    serial: u64,
    response: u8,
    remote_teid: Option<u32>,
    request: Vec<u8>,
    reply: Option<Vec<u8>>,
}

/// Bounded transactions at one local IP address and UDP port.
pub struct Peer {
    local: SocketAddr,
    config: Config,
    sent: BTreeMap<u32, Sent>,
    timers: BTreeSet<(Duration, u32)>,
    incoming: BTreeMap<IncomingKey, Incoming>,
    forget: VecDeque<(Duration, IncomingKey, u64)>,
    serial: u64,
}

impl Peer {
    /// Creates an empty table for the bound endpoint.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Configuration`] for an unspecified address, port zero or zero timer.
    pub fn new(local: SocketAddr, config: Config) -> Result<Self, Error> {
        if local.ip().is_unspecified()
            || local.port() == 0
            || config.t3_response.is_zero()
            || config.remember_for.is_zero()
        {
            return Err(Error::Configuration);
        }
        Ok(Self {
            local,
            config,
            sent: BTreeMap::new(),
            timers: BTreeSet::new(),
            incoming: BTreeMap::new(),
            forget: VecDeque::new(),
            serial: 0,
        })
    }

    fn check_remote(&self, remote: IpAddr) -> Result<(), Error> {
        if remote.is_unspecified() {
            return Err(Error::Configuration);
        }
        if remote.is_ipv4() != self.local.is_ipv4() {
            return Err(Error::AddressFamily);
        }
        Ok(())
    }

    /// Create a path to `remote`. Keep one per peer IP to preserve the
    /// probe interval, failure count and remote restart counter.
    ///
    /// # Errors
    ///
    /// The address is unspecified or uses a different address family.
    pub fn echo_path(&self, remote: IpAddr) -> Result<EchoPath, Error> {
        self.check_remote(remote)?;
        Ok(EchoPath {
            local: self.local,
            remote,
            last_echo: None,
            recovery: None,
            missed: 0,
            n3_requests: self.config.n3_requests,
        })
    }

    /// Send a new Echo Request on `path`. Use [`Message::path`] with the
    /// sequence number, Recovery and any required Sending Node Features.
    /// T3 retries keep the original sequence and do not start a new probe.
    ///
    /// # Errors
    ///
    /// Rejects requests less than 60 seconds apart (TS 23.007 §20.1),
    /// another endpoint's path, invalid messages and unavailable transactions.
    pub fn echo(
        &mut self,
        now: Duration,
        path: &mut EchoPath,
        message: &Message<'_>,
    ) -> Result<Datagram<'_>, Error> {
        if path.local != self.local {
            return Err(Error::WrongPath);
        }
        if !matches!(message.body, Body::EchoRequest(_)) {
            return Err(Error::Unsupported);
        }
        if let Some(last) = path.last_echo {
            let elapsed = now.saturating_sub(last);
            let minimum = Duration::from_secs(60);
            if elapsed < minimum {
                return Err(Error::EchoTooSoon(minimum - elapsed));
            }
        }
        let tx = self.start(now, path.remote, None, message)?;
        path.last_echo = Some(now);
        Ok(tx)
    }

    /// Starts a session transaction to UDP port 2123. `local_teid` is the TEID
    /// expected in the reply. Use [`Peer::echo`] for an Echo Request.
    /// The message header carries the peer's TEID and your chosen sequence number.
    ///
    /// # Errors
    ///
    /// Rejects invalid messages, reused outstanding sequence numbers, a full table,
    /// inconsistent TEIDs and incompatible IP address families.
    pub fn request(
        &mut self,
        now: Duration,
        remote: IpAddr,
        local_teid: u32,
        message: &Message<'_>,
    ) -> Result<Datagram<'_>, Error> {
        let kind = message.body.message_type();
        if !matches!(kind, 32 | 34 | 36) {
            return Err(Error::Unsupported);
        }
        self.check_remote(remote)?;
        if local_teid == 0 || (kind != 32 && message.header.teid == Some(0)) {
            return Err(Error::WrongTeid);
        }
        if let Some(sender) = sender(message) {
            if sender.teid != local_teid {
                return Err(Error::WrongTeid);
            }
            if kind != 36 && (sender.v4, sender.v6) != (remote.is_ipv4(), remote.is_ipv6()) {
                return Err(Error::AddressFamily);
            }
        }
        self.start(now, remote, Some(local_teid), message)
    }

    fn start(
        &mut self,
        now: Duration,
        remote: IpAddr,
        local_teid: Option<u32>,
        message: &Message<'_>,
    ) -> Result<Datagram<'_>, Error> {
        let sequence = message.header.sequence;
        if sequence >= COMMAND || message.header.piggybacked {
            return Err(Error::Unsupported);
        }
        let full = self.sent.len() == self.config.max_outstanding;
        let Entry::Vacant(slot) = self.sent.entry(sequence) else {
            return Err(Error::SequenceInUse);
        };
        if full {
            return Err(Error::Full);
        }
        let destination = SocketAddr::new(remote, PORT);
        let sent = slot.insert(Sent {
            destination,
            request_type: message.body.message_type(),
            local_teid,
            octets: encode(message)?,
            deadline: now.saturating_add(self.config.t3_response),
            retries: self.config.n3_requests,
        });
        self.timers.insert((sent.deadline, sequence));
        Ok(Datagram {
            source: self.local,
            destination,
            octets: &sent.octets,
        })
    }

    /// Receives a datagram sent to this endpoint. Responses match on both endpoints,
    /// sequence and type. Retransmissions after an answer get the stored reply.
    ///
    /// # Errors
    ///
    /// Reports an incomplete header, higher version, unsupported datagram, full table
    /// or reuse of a sequence number for a different request.
    pub fn receive<'p, 'a>(
        &'p mut self,
        now: Duration,
        source: SocketAddr,
        octets: &'a [u8],
    ) -> Result<Event<'p, 'a>, Error> {
        match octets.first().map(|b| b >> 5) {
            Some(0 | 1) => return Ok(Event::Ignored),
            Some(v) if v > 2 => return Err(Error::Version(v)),
            _ => {}
        }
        let (header, kind, _) =
            Header::decode(octets).ok_or(Error::Codec(crate::Error::TooShort {
                octets: octets.len(),
            }))?;
        let sequence = header.sequence;
        if source.is_ipv4() != self.local.is_ipv4()
            || source.ip().is_unspecified()
            || source.port() == 0
            || sequence >= COMMAND
        {
            return Ok(Event::Ignored);
        }
        if matches!(kind, 2 | 33 | 35 | 37) {
            return Ok(self.response(source, header, kind, octets));
        }
        if !matches!(kind, 1 | 32 | 34 | 36) || self.local.port() != PORT {
            return Ok(Event::Ignored);
        }
        if header.piggybacked || octets.len() > usize::from(u16::MAX) + 4 {
            return Err(Error::Unsupported);
        }
        let key = (source, sequence);
        self.expire(now);
        // The number is unique among the outstanding requests only (§7.6)
        if self
            .incoming
            .get(&key)
            .is_some_and(|previous| previous.reply.is_some() && previous.request != octets)
        {
            self.incoming.remove(&key);
        }
        let full = self.incoming.len() == self.config.max_incoming;
        let slot = match self.incoming.entry(key) {
            Entry::Vacant(slot) => slot,
            Entry::Occupied(entry) => {
                let previous = entry.into_mut();
                if previous.request != octets {
                    return Err(Error::SequenceInUse);
                }
                return Ok(match &previous.reply {
                    Some(reply) => Event::Replay(Datagram {
                        source: self.local,
                        destination: source,
                        octets: reply,
                    }),
                    None => Event::Duplicate,
                });
            }
        };
        if full {
            return Err(Error::Full);
        }
        let message = Message::decode(octets);
        let remote_teid = message.as_ref().ok().and_then(sender).map(|s| s.teid);
        self.serial = self.serial.wrapping_add(1);
        let id = RequestId {
            local: self.local,
            remote: source,
            sequence,
            serial: self.serial,
        };
        slot.insert(Incoming {
            serial: self.serial,
            response: kind + 1,
            remote_teid,
            request: octets.to_vec(),
            reply: None,
        });
        self.forget.push_back((
            now.saturating_add(self.config.remember_for),
            key,
            self.serial,
        ));
        Ok(Event::Request { id, message })
    }

    fn response<'a>(
        &mut self,
        source: SocketAddr,
        header: Header,
        kind: u8,
        octets: &'a [u8],
    ) -> Event<'_, 'a> {
        let sequence = header.sequence;
        let Entry::Occupied(slot) = self.sent.entry(sequence) else {
            return Event::Ignored;
        };
        let sent = slot.get();
        if sent.destination != source || sent.request_type + 1 != kind {
            return Event::Ignored;
        }
        let teid = sent.local_teid;
        self.timers.remove(&(sent.deadline, sequence));
        slot.remove();
        let result = if header.piggybacked {
            Err(Error::Unsupported)
        } else {
            Message::decode(octets)
                .map_err(Error::Codec)
                .and_then(|message| {
                    check_reply_teid(&message, teid)?;
                    Ok(message)
                })
        };
        match result {
            Ok(message) => Event::Reply {
                deviations: message.check(),
                message,
            },
            Err(error) => Event::Failed { sequence, error },
        }
    }

    /// Answers a received request once. The caller supplies the complete response,
    /// using the request's sequence number. Session responses also need a TEID.
    ///
    /// # Errors
    ///
    /// Rejects stale IDs, a second answer or an invalid or mismatched response.
    pub fn reply(
        &mut self,
        now: Duration,
        id: RequestId,
        message: &Message<'_>,
    ) -> Result<Datagram<'_>, Error> {
        self.expire(now);
        let Some(request) = self.incoming.get_mut(&(id.remote, id.sequence)) else {
            return Err(Error::UnknownRequest);
        };
        if id.local != self.local || id.serial != request.serial || request.reply.is_some() {
            return Err(Error::UnknownRequest);
        }
        if message.header.sequence != id.sequence || message.body.message_type() != request.response
        {
            return Err(Error::WrongReply);
        }
        check_reply_teid(message, request.remote_teid)?;
        let octets = request.reply.insert(encode(message)?);
        Ok(Datagram {
            source: self.local,
            destination: id.remote,
            octets,
        })
    }

    // Receipts expire in arrival order because they have one retention interval.
    fn expire(&mut self, now: Duration) {
        while let Some(&(deadline, key, serial)) = self.forget.front()
            && deadline <= now
        {
            self.forget.pop_front();
            if let Entry::Occupied(entry) = self.incoming.entry(key)
                && entry.get().serial == serial
            {
                entry.remove();
            }
        }
    }

    /// Returns the next outgoing request deadline, or `None` if no reply is due.
    pub fn next_timeout(&self) -> Option<Duration> {
        self.timers.first().map(|&(time, _)| time)
    }

    /// Returns one retry or failure due now. Call again until this returns `None`.
    pub fn poll_timeout(&mut self, now: Duration) -> Option<Timeout<'_>> {
        self.expire(now);
        let &(deadline, sequence) = self.timers.first()?;
        if deadline > now {
            return None;
        }
        self.timers.pop_first();
        let Entry::Occupied(slot) = self.sent.entry(sequence) else {
            return None;
        };
        let destination = slot.get().destination;
        if slot.get().retries == 0 {
            let request_type = slot.remove().request_type;
            return Some(Timeout::Expired {
                request_type,
                sequence,
                destination,
            });
        }
        let sent = slot.into_mut();
        sent.retries -= 1;
        sent.deadline = now.saturating_add(self.config.t3_response);
        self.timers.insert((sent.deadline, sequence));
        Some(Timeout::Retry(Datagram {
            source: self.local,
            destination,
            octets: &sent.octets,
        }))
    }
}

fn sender<'a>(message: &'a Message<'_>) -> Option<&'a FTeid> {
    match &message.body {
        Body::CreateSessionRequest(request) => request.sender_f_teid_for_control_plane().ok(),
        Body::ModifyBearerRequest(request) => request.sender_f_teid_for_control_plane().ok(),
        Body::DeleteSessionRequest(request) => request.sender_f_teid_for_control_plane().ok(),
        _ => None,
    }
}

fn encode(message: &Message<'_>) -> Result<Vec<u8>, Error> {
    if message.header.piggybacked || matches!(message.body, Body::Other { .. }) {
        return Err(Error::Unsupported);
    }
    if let Some(first) = message.check().into_iter().next() {
        return Err(Error::Invalid(first));
    }
    message.encode().map_err(Error::Codec)
}

fn check_reply_teid(message: &Message<'_>, expected: Option<u32>) -> Result<(), Error> {
    use CauseValue::*;
    if matches!(message.body, Body::EchoResponse(_)) {
        return match message.header.teid {
            None => Ok(()),
            Some(_) => Err(Error::WrongTeid),
        };
    }
    // With no matching context, or for protocol errors without a TEID lookup (§5.5.2).
    match message.header.teid {
        Some(0)
            if matches!(
                message.cause(),
                Some(
                    ContextNotFound
                        | InvalidMessageFormat
                        | InvalidLength
                        | MandatoryIeIncorrect
                        | MandatoryIeMissing
                        | ConditionalIeMissing
                )
            ) =>
        {
            Ok(())
        }
        Some(teid) if teid != 0 && expected.is_none_or(|value| value == teid) => Ok(()),
        _ => Err(Error::WrongTeid),
    }
}
