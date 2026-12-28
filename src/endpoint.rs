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
//! A GTPv2-C node on a Tokio UDP socket.
//!
//! An [`Endpoint`] runs a [`Node`] in a task of its own. It returns the requests of the peers
//! from [`incoming`](Endpoint::incoming), and the other events from [`event`](Endpoint::event).
//! A [`Handle`] sends requests. You can clone it and use it in any task.
//!
//! ```no_run
//! use oxirush_gtpv2c::{endpoint::Endpoint, node::NodeConfig, *};
//!
//! // An SGW without resources. It started 7 times
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut sgw = Endpoint::bind("10.0.0.2:2123".parse()?, NodeConfig::new(7)).await?;
//!     while let Some(incoming) = sgw.incoming().await {
//!         if let Body::CreateSessionRequest(create) = &incoming.message.body {
//!             let mme = create.sender_f_teid_for_control_plane().map_or(0, |mme| mme.teid);
//!             let answer = CreateSessionResponse::rejected(CauseValue::NoResourcesAvailable);
//!             // One failed answer does not end the loop
//!             if let Err(error) = incoming.respond(Message::tunnel(mme, 0, answer)).await {
//!                 eprintln!("no answer: {error}");
//!             }
//!         }
//!     }
//!     Ok(())
//! }
//! ```
//!
//! The node answers Echo Requests and sends requests again, also while your tasks are busy. The
//! documentation of [`node`](crate::node) lists what the node does and what you do.
//!
//! # Which method to use
//!
//! | To send | Use |
//! |---------|-----|
//! | A request | [`Handle::request`] |
//! | A command or a Context Request, whose reply needs an answer | [`Handle::exchange`] |
//! | A message without a response, such as a Stop Paging Indication | [`Handle::with`] and [`Node::request`] |
//! | The answer to a request | [`Incoming::respond`] |
//! | An answer with a request of yours in the same datagram | [`Incoming::respond_with_request`] |
//!
//! A method that waits for the peer can take [`NodeConfig::t3_response`] times
//! [`NodeConfig::n3_requests`] + 1. Do not await it in the task that calls
//! [`incoming`](Endpoint::incoming), because the peer can send you a request first.
//!
//! # Addresses and ports
//!
//! - An endpoint has one socket. It receives requests and sends its own from the same port.
//! - Bind it to one address. On a host with several addresses, the answers of a socket on
//!   `0.0.0.0` can have the wrong source address (§4.2.2.2).
//! - A peer can send its requests from any port. The endpoint answers to that port (§4.2.1.2).
//!   Send yours to port 2123 ([`PORT`](crate::node::PORT)).
//! - A response from another address or port than the one that you asked is not matched. It is
//!   an [`Event::Violation`], and the request ends with [`Failure::Timeout`].
//!
//! # When a queue is full
//!
//! [`Queues`] has the limits. If the queue of requests is full, the endpoint drops a request,
//! and you get it when the peer sends it again. An event that does not fit is lost.
//! [`Statistics`] counts both.

use std::boxed::Box;
use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;
use std::vec;

use tokio::net::UdpSocket;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::message::{Message, OwnedMessage};
use crate::node::{
    Encoded, Event, Failure, Node, NodeConfig, NodeError, Received, RequestId, Transmit,
};

/// The size of the largest datagram.
const DATAGRAM: usize = 65_535;

/// The size of each queue of an [`Endpoint`], and the limit of its own requests. 0 is taken as 1.
///
/// A call waits while its queue is full, or while the limit is reached. A future that you keep
/// but do not poll can hold up the calls behind it until you drop it.
#[derive(Debug, Clone, Copy)]
pub struct Queues {
    /// Requests and other calls of the [`Handle`]s, before the node processes them.
    /// Default: 1,024.
    pub commands: usize,
    /// Requests of the [`Handle`]s that wait for their response, for all peers together. The next
    /// request waits until one of them ends. Default: 65,536.
    ///
    /// A request to a peer that does not answer keeps its place for [`NodeConfig::t3_response`]
    /// times [`NodeConfig::n3_requests`] + 1. With a low limit, requests to the other peers wait
    /// for it. A request of [`Handle::with`] does not count.
    pub requests: usize,
    /// Requests of peers that wait for [`Endpoint::incoming`]. Default: 1,024.
    pub incoming: usize,
    /// The memory of the waiting requests, without their strings, in octets. Default: 64 MiB.
    ///
    /// A decoded request can take much more memory than its datagram. A request that does not
    /// fit is dropped, unless the queue is empty.
    pub incoming_octets: usize,
    /// Events that wait for [`Endpoint::event`]. Default: 1,024. An [`Event::Violation`] can
    /// hold a datagram of 64 KiB.
    pub events: usize,
}

impl Default for Queues {
    fn default() -> Self {
        Self {
            commands: 1024,
            requests: 65_536,
            incoming: 1024,
            incoming_octets: 64 << 20,
            events: 1024,
        }
    }
}

/// A UDP write that failed locally. It has no octets of the datagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct SendError {
    /// The peer.
    pub to: SocketAddr,
    /// The message type of the datagram, or of its first message.
    pub message_type: Option<u8>,
    /// The sequence number of that message.
    pub sequence: Option<u32>,
    /// The kind of the socket error.
    pub kind: io::ErrorKind,
    /// The system error code, if available.
    pub raw_os_error: Option<i32>,
}

impl core::fmt::Display for SendError {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "UDP send to {} failed: {}", self.to, self.kind)
    }
}

impl std::error::Error for SendError {}

/// What an [`Endpoint`] sent, received and dropped since it started.
///
/// [`Node::counters`] counts what the node dropped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Statistics {
    /// Requests of peers that were dropped because the queue was full.
    pub incoming_dropped: u64,
    /// Events that were dropped because the queue was full.
    pub events_dropped: u64,
    /// Datagrams that the socket did not send because of an error.
    pub send_errors: u64,
    /// Errors of the socket while receiving.
    pub receive_errors: u64,
    /// Datagrams that were received.
    pub received: u64,
    /// Datagrams that were sent.
    pub sent: u64,
}

/// The counters behind [`Statistics`]. Only the task writes them.
#[derive(Debug, Default)]
struct Counts {
    incoming_dropped: AtomicU64,
    events_dropped: AtomicU64,
    send_errors: AtomicU64,
    receive_errors: AtomicU64,
    received: AtomicU64,
    sent: AtomicU64,
}

fn count(counter: &AtomicU64) {
    counter.fetch_add(1, Ordering::Relaxed);
}

/// An error of a request or of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EndpointError {
    /// The request ended without a usable response.
    Failed(Failure),
    /// The peer rejected the message of [`Handle::exchange`] with this Failure Indication or
    /// Context Response. It needs no answer.
    Rejected(OwnedMessage),
    /// The socket failed to send an answer, or a request for the first time.
    Send(SendError),
    /// The node refused the request or the answer.
    Node(NodeError),
    /// The message is for another method: see [which method to use](self#which-method-to-use).
    WrongMethod,
    /// The endpoint has ended.
    Closed,
}

impl core::fmt::Display for EndpointError {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Self::Failed(failure) => write!(f, "{failure}"),
            Self::Rejected(message) => {
                write!(f, "the peer rejected the message with {message}")?;
                message
                    .cause()
                    .map_or(Ok(()), |cause| write!(f, ": {cause}"))
            }
            Self::Send(error) => write!(f, "{error}"),
            Self::Node(error) => write!(f, "not sent: {error}"),
            Self::WrongMethod => write!(
                f,
                "not sent: `exchange` sends a command or a Context Request, and `request` another \
                 message that has a response"
            ),
            Self::Closed => write!(f, "the endpoint has ended"),
        }
    }
}

impl std::error::Error for EndpointError {}

/// A message of a peer, with the means to answer it.
///
/// If you drop it without an answer, the node forgets it, and you get it again when the peer
/// sends it again. An `Incoming` does not keep the endpoint running.
#[derive(Debug)]
pub struct Incoming {
    /// The message.
    pub message: OwnedMessage,
    /// Who sent the message, and what the answer needs of it.
    pub request: Received,
    commands: mpsc::Sender<Command>,
    returns: mpsc::UnboundedSender<Returned>,
    answered: bool,
    /// The size of the request in the queue ([`Queues::incoming_octets`]).
    held: usize,
}

impl Drop for Incoming {
    fn drop(&mut self) {
        if !self.answered {
            let _ = self
                .returns
                .send(Returned::Unanswered(self.request.clone()));
        }
    }
}

impl Incoming {
    /// Answers the message, and waits until the socket has sent the answer.
    ///
    /// The node writes the sequence number, and the priority of the request if `message` has
    /// none. It sends the same answer again if the peer sends the request again.
    ///
    /// Two answers have a reply themselves: a Bearer Request that answers a command, and a
    /// Context Response that accepts. For them this waits for the reply and returns it. For
    /// all others it returns `None`.
    ///
    /// If you drop the future, the answer can still be sent.
    ///
    /// # Errors
    ///
    /// - [`EndpointError::Node`]: the message is not an answer of the request, does not encode, or
    ///   comes after [`NodeConfig::keep`]. The node forgets the request.
    /// - [`EndpointError::Send`]: the socket could not send the answer. The node keeps it, and
    ///   sends it when the peer sends the request again.
    /// - [`EndpointError::Failed`]: the reply to the answer did not come.
    /// - [`EndpointError::Closed`]: the endpoint has ended.
    pub async fn respond(
        self,
        message: Message<'_>,
    ) -> Result<Option<OwnedMessage>, EndpointError> {
        let reply = self.answer(message, None).await?;
        Ok(reply.map(|reply| reply.message))
    }

    /// Answers the request, sends a request of yours in the same datagram (§5.5.1), and waits
    /// for the response to yours.
    ///
    /// This is a Create Bearer Request after a Create Session Response, or a Modify Bearer
    /// Request after a Create Bearer Response.
    ///
    /// # Errors
    ///
    /// Those of [`respond`](Self::respond). [`NodeError::WrongPiggyback`] says that `next` cannot
    /// follow this response. After [`EndpointError::Send`], the peer gets both messages when it
    /// sends its request again, but its response to `next` is an [`Event::Violation`].
    pub async fn respond_with_request(
        self,
        response: Message<'_>,
        next: Message<'_>,
    ) -> Result<OwnedMessage, EndpointError> {
        let reply = self.answer(response, Some(next)).await?;
        Ok(reply.ok_or(EndpointError::Closed)?.message)
    }

    async fn answer(mut self, response: Message<'_>, next: Option<Message<'_>>) -> Answer {
        let answer = Encoded::answer(&self.request, response, next).map_err(EndpointError::Node)?;
        let slot = self.commands.reserve().await;
        let slot = slot.map_err(|_| EndpointError::Closed)?;
        // From here on the task has the request, also if this future is dropped
        self.answered = true;
        let request = self.request.clone();
        let (reply, answered) = Waiting::new(&self.returns);
        slot.send(Command::Respond {
            request,
            answer,
            reply,
        });
        answered.wait(&self.commands).await
    }
}

/// The reply to a message of the node.
#[derive(Debug)]
struct Reply {
    id: RequestId,
    message: OwnedMessage,
    /// What the answer to the reply needs, if it needs one.
    received: Option<Received>,
}

/// The end of a request or of an answer. An answer without a reply gives `None`.
type Answer = Result<Option<Reply>, EndpointError>;

/// What comes back to the task when the caller drops it.
#[derive(Debug)]
enum Returned {
    /// The request of an [`Incoming`] without an answer.
    Unanswered(Received),
    /// A reply that arrived before its future was dropped.
    Untaken(Reply),
}

/// Waits for the end of a request or of an answer. If it is dropped, the reply that has
/// already arrived goes back to the task.
struct Waiting<'a> {
    answer: oneshot::Receiver<Answer>,
    returns: &'a mpsc::UnboundedSender<Returned>,
}

impl<'a> Waiting<'a> {
    fn new(returns: &'a mpsc::UnboundedSender<Returned>) -> (oneshot::Sender<Answer>, Self) {
        let (reply, answer) = oneshot::channel();
        (reply, Self { answer, returns })
    }

    async fn wait(mut self, commands: &mpsc::Sender<Command>) -> Answer {
        answer_to(commands, &mut self.answer).await?
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        // After this, the task keeps a reply that it cannot give to the future
        self.answer.close();
        if let Ok(Ok(Some(reply))) = self.answer.try_recv() {
            let _ = self.returns.send(Returned::Untaken(reply));
        }
    }
}

/// Waits for the answer to a command in the queue.
///
/// A caller that has its place in the queue when the task ends can queue its command after the end.
/// Nobody takes this command, so its answer never comes: the end of the queue is the answer.
async fn answer_to<T>(
    commands: &mpsc::Sender<Command>,
    answer: &mut oneshot::Receiver<T>,
) -> Result<T, EndpointError> {
    tokio::select! {
        biased;
        answer = &mut *answer => answer.map_err(|_| EndpointError::Closed),
        // The answer can come just before the end: look at it once more
        () = commands.closed() => answer.try_recv().map_err(|_| EndpointError::Closed),
    }
}

/// A closure of [`Handle::with`].
type OnNode = Box<dyn FnOnce(&mut Node, Duration) + Send>;

enum Command {
    Request {
        to: SocketAddr,
        message: Encoded,
        reply: oneshot::Sender<Answer>,
        place: OwnedSemaphorePermit,
    },
    Respond {
        request: Received,
        answer: Encoded,
        reply: oneshot::Sender<Answer>,
    },
    On(OnNode),
}

/// A GTPv2-C node on a UDP socket, in a task of its own. See the [module](self).
///
/// Dropping the endpoint ends the task. Use [`close`](Self::close) to wait until the socket is
/// free.
#[derive(Debug)]
pub struct Endpoint {
    handle: Handle,
    incoming: mpsc::Receiver<Incoming>,
    /// The memory of the waiting requests of peers.
    queued: Arc<AtomicUsize>,
    events: mpsc::Receiver<Event>,
    /// Dropping it ends the task.
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

/// Sends requests and reads the state of the node of an [`Endpoint`], from any task.
///
/// A handle does not keep the endpoint running. After the endpoint has ended, the methods that
/// need the node return [`EndpointError::Closed`].
#[derive(Debug, Clone)]
pub struct Handle {
    local: SocketAddr,
    commands: mpsc::Sender<Command>,
    returns: mpsc::UnboundedSender<Returned>,
    /// The places for requests in progress ([`Queues::requests`]).
    places: Arc<Semaphore>,
    counts: Arc<Counts>,
}

impl Endpoint {
    /// Binds a UDP socket to `address`, usually on [`PORT`](crate::node::PORT), and starts a
    /// node on it.
    ///
    /// # Errors
    ///
    /// The error of the socket if it does not bind.
    pub async fn bind(address: SocketAddr, config: NodeConfig) -> io::Result<Self> {
        Self::bind_with(address, config, Queues::default()).await
    }

    /// Binds a UDP socket to `address` and starts a node on it, with queues of the given size.
    ///
    /// # Errors
    ///
    /// The error of the socket if it does not bind.
    pub async fn bind_with(
        address: SocketAddr,
        config: NodeConfig,
        queues: Queues,
    ) -> io::Result<Self> {
        let socket = UdpSocket::bind(address).await?;
        let local = socket.local_addr()?;
        // Tokio accepts neither 0 nor more than this
        let size = |entries: usize| entries.clamp(1, Semaphore::MAX_PERMITS);
        let (commands, command_queue) = mpsc::channel(size(queues.commands));
        let (incoming_queue, incoming) = mpsc::channel(size(queues.incoming));
        let (event_queue, events) = mpsc::channel(size(queues.events));
        let (returns, returned) = mpsc::unbounded_channel();
        let (stop, stopped) = oneshot::channel();
        let handle = Handle {
            local,
            commands,
            returns,
            places: Arc::new(Semaphore::new(size(queues.requests))),
            counts: Arc::default(),
        };
        let queued = Arc::new(AtomicUsize::new(0));
        let task = Task {
            socket,
            handle: handle.clone(),
            node: Node::new(config),
            start: Instant::now(),
            commands: command_queue,
            returned,
            incoming: incoming_queue,
            queued: queued.clone(),
            incoming_octets: queues.incoming_octets,
            events: event_queue,
            pending: BTreeMap::new(),
        };
        Ok(Self {
            handle,
            incoming,
            queued,
            events,
            stop,
            task: tokio::spawn(task.run(stopped)),
        })
    }

    /// Ends the endpoint, and waits until its socket is free.
    ///
    /// Requests that wait for a response end with [`EndpointError::Closed`].
    pub async fn close(self) {
        let Self { stop, task, .. } = self;
        drop(stop);
        let _ = task.await;
    }

    /// Returns a handle to the node.
    pub fn handle(&self) -> Handle {
        self.handle.clone()
    }

    /// Waits for the next request of a peer. Returns `None` after the endpoint has ended.
    ///
    /// Commands and messages without a response, such as a Stop Paging Indication, come here
    /// too.
    ///
    /// You can use it in `tokio::select!`: no request is lost if another branch completes first.
    pub async fn incoming(&mut self) -> Option<Incoming> {
        let incoming = self.incoming.recv().await?;
        self.queued.fetch_sub(incoming.held, Ordering::Relaxed);
        Some(incoming)
    }

    /// Waits for the next event that is not a request, such as a restart or a violation.
    /// Returns `None` after the endpoint has ended.
    ///
    /// You can use it in `tokio::select!`: no event is lost if another branch completes first.
    pub async fn event(&mut self) -> Option<Event> {
        self.events.recv().await
    }
}

impl Handle {
    /// Returns the address of the socket.
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Returns what the endpoint sent, received and dropped.
    pub fn statistics(&self) -> Statistics {
        let read = |count: &AtomicU64| count.load(Ordering::Relaxed);
        Statistics {
            incoming_dropped: read(&self.counts.incoming_dropped),
            events_dropped: read(&self.counts.events_dropped),
            send_errors: read(&self.counts.send_errors),
            receive_errors: read(&self.counts.receive_errors),
            received: read(&self.counts.received),
            sent: read(&self.counts.sent),
        }
    }

    /// Sends a request to `to`, usually on [`PORT`](crate::node::PORT), and waits for its
    /// response.
    ///
    /// The response can be a rejection: look at [`Message::cause`]. The node writes the sequence
    /// number, so the one in the header has no effect.
    ///
    /// If you drop the future, the node does not send the request again. A response that still
    /// arrives is an [`Event::Response`].
    ///
    /// # Errors
    ///
    /// - [`EndpointError::Failed`]: no usable response came.
    /// - [`EndpointError::Send`]: the socket could not send the request the first time.
    /// - [`EndpointError::Node`]: the message is not a request, or does not encode.
    /// - [`EndpointError::WrongMethod`]: the message has no response, or is for
    ///   [`exchange`](Self::exchange).
    /// - [`EndpointError::Closed`]: the endpoint has ended.
    pub async fn request(
        &self,
        to: SocketAddr,
        message: Message<'_>,
    ) -> Result<OwnedMessage, EndpointError> {
        Ok(self.send(to, message, false).await?.message)
    }

    /// Sends a command or a Context Request to `to`, and waits for the reply that you must
    /// answer.
    ///
    /// The reply to a command is a Create, Update or Delete Bearer Request. The reply to a
    /// Context Request is a Context Response, which you answer with a Context Acknowledge.
    ///
    /// ```no_run
    /// # use oxirush_gtpv2c::{endpoint::*, *};
    /// # async fn run(mme: Handle, sgw: std::net::SocketAddr, command: OwnedMessage, updated: OwnedMessage) -> Result<(), EndpointError> {
    /// // A Modify Bearer Command
    /// let update = mme.exchange(sgw, command).await?;
    /// println!("{}", update.message); // Update Bearer Request
    /// update.respond(updated).await?;
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    ///
    /// Those of [`request`](Self::request), and [`EndpointError::Rejected`] if the peer rejects
    /// the message.
    pub async fn exchange(
        &self,
        to: SocketAddr,
        message: Message<'_>,
    ) -> Result<Incoming, EndpointError> {
        let reply = self.send(to, message, true).await?;
        match reply.received {
            Some(received) => Ok(self.incoming(received, reply.message, 0)),
            None => Err(EndpointError::Rejected(reply.message)),
        }
    }

    async fn send(
        &self,
        to: SocketAddr,
        message: Message<'_>,
        exchange: bool,
    ) -> Result<Reply, EndpointError> {
        // Here, and not in the task, which all senders share
        let message = Encoded::request(message).map_err(EndpointError::Node)?;
        if !message.replied || message.begins_exchange() != exchange {
            return Err(EndpointError::WrongMethod);
        }
        let place = self.places.clone().acquire_owned().await;
        let place = place.map_err(|_| EndpointError::Closed)?;
        let (reply, answer) = Waiting::new(&self.returns);
        self.command(Command::Request {
            to,
            message,
            reply,
            place,
        })
        .await?;
        answer
            .wait(&self.commands)
            .await?
            .ok_or(EndpointError::Closed)
    }

    async fn command(&self, command: Command) -> Result<(), EndpointError> {
        let sent = self.commands.send(command).await;
        sent.map_err(|_| EndpointError::Closed)
    }

    fn incoming(&self, request: Received, message: OwnedMessage, held: usize) -> Incoming {
        Incoming {
            message,
            request,
            commands: self.commands.clone(),
            returns: self.returns.clone(),
            answered: false,
            held,
        }
    }

    /// Runs `with` on the node, in the task of the endpoint, and returns its result.
    ///
    /// Use it for the methods of [`Node`] that the handle does not have. The second argument of
    /// the closure is the time to pass to a method that takes a `now`. The endpoint does nothing
    /// else until the closure returns.
    ///
    /// If the closure sends a request, its end comes from [`Endpoint::event`]. The closure
    /// returns before the socket sends. [`Statistics::send_errors`] counts the failures.
    ///
    /// A panic in the closure ends the endpoint.
    ///
    /// ```no_run
    /// # use oxirush_gtpv2c::{endpoint::*, *};
    /// # async fn run(sgw: Handle, mme: std::net::SocketAddr) -> Result<(), Box<dyn std::error::Error>> {
    /// // A message without a response
    /// let stop = Message::tunnel(11, 0, StopPagingIndication::default());
    /// sgw.with(move |node, now| node.request(now, mme, stop)).await??;
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    ///
    /// [`EndpointError::Closed`] if the endpoint has ended.
    pub async fn with<T: Send + 'static>(
        &self,
        with: impl FnOnce(&mut Node, Duration) -> T + Send + 'static,
    ) -> Result<T, EndpointError> {
        let (reply, mut result) = oneshot::channel();
        self.command(Command::On(Box::new(move |node, now| {
            let _ = reply.send(with(node, now));
        })))
        .await?;
        answer_to(&self.commands, &mut result).await
    }
}

struct Task {
    socket: UdpSocket,
    /// For each [`Incoming`], and the counters.
    handle: Handle,
    node: Node,
    start: Instant,
    commands: mpsc::Receiver<Command>,
    returned: mpsc::UnboundedReceiver<Returned>,
    incoming: mpsc::Sender<Incoming>,
    /// The memory of the waiting requests of peers, and its limit.
    queued: Arc<AtomicUsize>,
    incoming_octets: usize,
    events: mpsc::Sender<Event>,
    /// The futures that wait for a reply, and their places.
    pending: BTreeMap<RequestId, (oneshot::Sender<Answer>, Option<OwnedSemaphorePermit>)>,
}

/// Ends the requests that wait for a place, also after a panic in a closure of [`Handle::with`].
impl Drop for Task {
    fn drop(&mut self) {
        self.handle.places.close();
    }
}

impl Task {
    async fn run(mut self, mut stopped: oneshot::Receiver<()>) {
        let mut buffer = vec![0; DATAGRAM];
        let timer = tokio::time::sleep_until(self.start);
        tokio::pin!(timer);
        // The timer is set again only when it has ended, and not for each request. It can end too
        // early, when the request that it was set for has its response, but never too late: a
        // later request has a later time
        let mut set = false;
        loop {
            // Failures of requests and answers were reported when they were sent
            let _ = self.transmit().await;
            self.distribute();
            // A time beyond what an Instant holds is never
            if !set
                && let Some(at) = self.node.poll_timeout()
                && let Some(wake) = self.start.checked_add(at)
            {
                timer.as_mut().reset(wake);
                set = true;
            }
            tokio::select! {
                _ = &mut stopped => return,
                received = self.socket.recv_from(&mut buffer) => match received {
                    Ok((length, from)) => {
                        count(&self.handle.counts.received);
                        let now = self.start.elapsed();
                        self.node.handle_datagram(now, from, &buffer[..length]);
                    }
                    Err(_) => count(&self.handle.counts.receive_errors),
                },
                Some(returned) = self.returned.recv() => match returned {
                    Returned::Unanswered(request) => self.node.forget(&request),
                    Returned::Untaken(reply) => self.untaken(reply),
                },
                Some(command) = self.commands.recv() => self.command(command).await,
                () = &mut timer, if set => {
                    set = false;
                    self.timeout();
                }
            }
        }
    }

    async fn command(&mut self, command: Command) {
        let now = self.start.elapsed();
        match command {
            Command::Request {
                to,
                message,
                reply,
                place,
            } => {
                if !reply.is_closed() {
                    let sent = self.node.send_request(now, to, message).map(Some);
                    self.sent(sent, reply, Some(place)).await;
                }
            }
            Command::Respond {
                request,
                answer,
                reply,
            } => {
                let sent = self.node.send_answer(now, &request, answer);
                if sent.is_err() {
                    // The caller has no `Incoming` any more to try again with
                    self.node.forget(&request);
                }
                self.sent(sent, reply, None).await;
            }
            Command::On(on) => on(&mut self.node, now),
        }
    }

    /// Sends the datagram of a request or of an answer, and keeps the future that waits for its
    /// reply, or ends it.
    async fn sent(
        &mut self,
        sent: Result<Option<RequestId>, NodeError>,
        reply: oneshot::Sender<Answer>,
        place: Option<OwnedSemaphorePermit>,
    ) {
        let written = self.transmit().await;
        let end = match (sent, written) {
            (Ok(Some(id)), Ok(())) => {
                self.pending.insert(id, (reply, place));
                return;
            }
            (Ok(None), Ok(())) => Ok(None),
            (Ok(id), Err(error)) => {
                id.map(|id| self.node.cancel(id));
                Err(EndpointError::Send(error))
            }
            (Err(error), _) => Err(EndpointError::Node(error)),
        };
        let _ = reply.send(end);
    }

    /// Sends the datagrams of the node. Returns the first error.
    async fn transmit(&mut self) -> Result<(), SendError> {
        let mut result = Ok(());
        while let Some(transmit) = self.node.poll_transmit() {
            result = result.and(self.send(transmit).await);
        }
        result
    }

    async fn send(&self, Transmit { to, octets }: Transmit) -> Result<(), SendError> {
        let address = match to {
            SocketAddr::V4(v4) if self.handle.local.is_ipv6() => {
                SocketAddr::new(v4.ip().to_ipv6_mapped().into(), v4.port())
            }
            to => to,
        };
        if let Err(error) = self.socket.send_to(&octets, address).await {
            count(&self.handle.counts.send_errors);
            let header = crate::Header::decode(&octets);
            return Err(SendError {
                to,
                message_type: header.map(|(_, message_type, _)| message_type),
                sequence: header.map(|(header, ..)| header.sequence),
                kind: error.kind(),
                raw_os_error: error.raw_os_error(),
            });
        }
        count(&self.handle.counts.sent);
        Ok(())
    }

    /// Sends the requests again whose time is over, but not those whose future was dropped.
    fn timeout(&mut self) {
        let now = self.start.elapsed();
        let mut dropped = vec![];
        for id in self.node.due(now) {
            if self
                .pending
                .get(&id)
                .is_some_and(|(reply, _)| reply.is_closed())
            {
                dropped.push(id);
            }
        }
        for id in dropped {
            self.node.cancel(id);
            self.pending.remove(&id);
        }
        self.node.handle_timeout(now);
    }

    /// Gives the events of the node to the futures and to the queues.
    fn distribute(&mut self) {
        while let Some(event) = self.node.poll_event() {
            match event {
                Event::Response {
                    request,
                    message,
                    acknowledge,
                } => self.reply(Reply {
                    id: request,
                    message,
                    received: acknowledge,
                }),
                Event::Request { request, message } => match request.command {
                    Some(id) => self.reply(Reply {
                        id,
                        message,
                        received: Some(request),
                    }),
                    None => self.incoming(request, message),
                },
                Event::Failed {
                    request,
                    to,
                    failure,
                } => match self.pending.remove(&request) {
                    Some((reply, _)) => {
                        let _ = reply.send(Err(EndpointError::Failed(failure)));
                    }
                    None => self.event(Event::Failed {
                        request,
                        to,
                        failure,
                    }),
                },
                other => self.event(other),
            }
        }
    }

    fn reply(&mut self, reply: Reply) {
        match self.pending.remove(&reply.id) {
            Some((future, _)) => {
                if let Err(Ok(Some(reply))) = future.send(Ok(Some(reply))) {
                    self.untaken(reply);
                }
            }
            None => self.untaken(reply),
        }
    }

    /// Queues a reply that no future waits for: the request that answers a command as a request,
    /// and another one as an event.
    fn untaken(&mut self, reply: Reply) {
        match reply.received {
            Some(request) if request.command.is_some() => self.incoming(request, reply.message),
            acknowledge => self.event(Event::Response {
                request: reply.id,
                message: reply.message,
                acknowledge,
            }),
        }
    }

    /// Queues a request for the caller. If it does not fit, the node forgets it.
    fn incoming(&mut self, request: Received, message: OwnedMessage) {
        let held = size_of::<Incoming>() + message.body.heap_size();
        // Before the caller can take the request
        let queued = self.queued.fetch_add(held, Ordering::Relaxed);
        let fits = queued == 0 || queued.saturating_add(held) <= self.incoming_octets;
        if fits && let Ok(slot) = self.incoming.try_reserve() {
            slot.send(self.handle.incoming(request, message, held));
        } else {
            self.node.forget(&request);
            self.queued.fetch_sub(held, Ordering::Relaxed);
            count(&self.handle.counts.incoming_dropped);
        }
    }

    /// Queues an event for the caller. If the queue is full, the event is lost.
    fn event(&self, event: Event) {
        if self.events.try_send(event).is_err() {
            count(&self.handle.counts.events_dropped);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A caller that has its place in the queue when the task ends can queue its command after the
    /// end. It does not wait for ever, whether the endpoint was closed, a closure panicked or the
    /// runtime of the endpoint shut down.
    #[test]
    fn a_command_queued_after_the_end_does_not_wait() {
        let new = || {
            let mut builder = tokio::runtime::Builder::new_current_thread();
            builder.enable_all().build().unwrap()
        };
        let caller = new();
        for end in ["close", "panic", "shutdown"] {
            let config = NodeConfig::new(7);
            let runtime = new();
            let any = SocketAddr::from(([127, 0, 0, 1], 0));
            let endpoint = runtime.block_on(Endpoint::bind(any, config)).unwrap();
            let handle = endpoint.handle();
            let place = caller.block_on(handle.commands.reserve()).unwrap();
            match end {
                "close" => runtime.block_on(endpoint.close()),
                "panic" => {
                    let panicked = runtime.block_on(handle.with(|_, _| panic!("on purpose")));
                    assert_eq!(panicked, Err::<(), _>(EndpointError::Closed));
                }
                _ => drop(runtime),
            }
            let (reply, mut answer) = oneshot::channel::<()>();
            place.send(Command::On(Box::new(move |_, _| drop(reply))));
            let answer = caller.block_on(async {
                let answer = answer_to(&handle.commands, &mut answer);
                tokio::time::timeout(Duration::from_secs(5), answer).await
            });
            assert_eq!(answer, Ok(Err(EndpointError::Closed)), "{end}");
        }
    }
}
