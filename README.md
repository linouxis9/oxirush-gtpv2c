# oxirush-gtpv2c

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

Encode, decode and check GTPv2-C messages in Rust (3GPP TS 29.274 V19.6.0).

- Every message of the specification, as a Rust struct. A decoded message
  encodes back to the same octets.
- A check that says what is wrong with a message, and how to answer it.
- Messages as JSON trees, which you can edit by path.
- A node on a UDP socket that sends requests again, recognizes duplicates and
  detects restarts. With Tokio, or on your own socket.
- `no_std` with `alloc`, except for the Tokio part, and no `unsafe` code.

GTPv2-C is the control protocol of a 4G core. The MME, the SGW and the PGW use
it to create sessions for phones. A 4G and a 5G core use it on the N26
interface when a phone moves between them. A message consists of *information
elements* (IEs), such as the IMSI of the subscriber.

## Installation

Until the first crates.io release, add the Git dependency to `Cargo.toml`.

```toml
[dependencies]
oxirush-gtpv2c = { git = "https://github.com/linouxis9/oxirush-gtpv2c", features = ["endpoint", "tree"] }
# For the examples on this page
tokio = { version = "1.38", features = ["macros", "rt-multi-thread"] }
hex = "0.4"
```

| Feature | Adds |
|---------|------|
| `std`, enabled by default | A random first sequence number for each `Node` |
| `endpoint` | The module `endpoint`: a node on a Tokio UDP socket. It enables `node` and `std` |
| `node` | The module `node`: requests and responses with their retransmissions, without I/O |
| `tree` | Messages as JSON trees, and paths to read and edit them |

For `no_std`, set `default-features = false`. The first sequence number of a `Node` then
comes from its restart counter. The minimum supported Rust version is 1.88.
`cargo doc --open -p oxirush-gtpv2c` shows the API.

Use `oxirush_gtpv2c::identity::Plmn` for a PLMN and
`oxirush_gtpv2c::tree` for the JSON tree types. These re-exports give you
the types the codec uses. If you also depend directly on `oxirush-utils`,
copy its exact `git` URL and `rev` from this crate's `Cargo.toml`. A branch
and a pinned revision can give Cargo two copies of the types, even at the
same commit.

## Exchange an Echo Request and Response

```rust
use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // An MME asks an SGW whether it is alive. The message has sequence number 1, and
    // the restart counter of the MME, 5
    let octets = Message::path(1, EchoRequest::new(5)).encode()?;
    assert_eq!(hex::encode(&octets), "40010009000001000300010005");

    // The SGW decodes the message and reads its IE
    let message = Message::decode(&octets)?;
    assert_eq!(message.to_string(), "Echo Request (sequence 1)");
    assert_eq!(message.body::<EchoRequest>()?.recovery()?, 5);

    // The SGW answers with the same sequence number, and its own restart counter
    let response = Message::path(message.header.sequence, EchoResponse::new(9));
    assert_eq!(hex::encode(response.encode()?), "40020009000001000300010009");
    Ok(())
}
```

## Exchange requests over UDP

An `Endpoint` runs a node on a UDP socket, in a task of its own. `incoming()`
returns the requests of the peers, and `event()` the other events, such as a
restart of a peer. A `Handle` can be cloned: use it in any task to send
requests. This needs the feature `endpoint`.

```rust,no_run
use oxirush_gtpv2c::endpoint::Endpoint;
use oxirush_gtpv2c::node::NodeConfig;
use oxirush_gtpv2c::*;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // An MME that started 7 times
    let mut endpoint = Endpoint::bind("10.0.0.1:2123".parse()?, NodeConfig::new(7)).await?;
    let mme = endpoint.handle();
    // The SGW can end a session. The MME accepts, for the TEID 22 of the SGW
    tokio::spawn(async move {
        while let Some(incoming) = endpoint.incoming().await {
            if let Body::DeleteBearerRequest(_) = &incoming.message.body {
                let accepted = DeleteBearerResponse::rejected(CauseValue::RequestAccepted);
                // One failed answer does not end the loop
                if let Err(error) = incoming.respond(Message::tunnel(22, 0, accepted)).await {
                    eprintln!("no answer: {error}");
                }
            }
        }
    });
    // The MME releases a session. The endpoint writes the sequence number in place of the 0
    let release = DeleteSessionRequest::default().with_linked_eps_bearer_id(5);
    let response = mme.request("10.0.0.2:2123".parse()?, Message::tunnel(22, 0, release)).await?;
    // The response can be a rejection
    println!("{response}: {:?}", response.cause());
    Ok(())
}
```

If no response comes, the endpoint sends the request again after 3, 6 and 9
seconds. After 12 seconds, `request()` returns `EndpointError::Failed`. It
returns `EndpointError::Send` if the socket cannot send the request.

| To send | Use |
|---------|-----|
| A request | `Handle::request` |
| A command or a Context Request, whose reply needs an answer | `Handle::exchange` |
| The answer to a request | `Incoming::respond` |
| An answer with a request of yours in the same datagram | `Incoming::respond_with_request` |

If your program does not take the requests or the events fast enough, the
endpoint drops some. `Handle::statistics()` counts them.

[`examples/session.rs`](examples/session.rs) has both sides of a session. Run it
with `cargo run --example session --features endpoint`.

## Which function to use

| You want | Use |
|----------|-----|
| To read a message and drop it | `Message::decode`, which borrows from the buffer |
| To keep a message | `Message::decode_owned`, which copies |
| To keep some of the messages | `Message::decode`, then `into_owned()` for those |
| To read a datagram that can have several messages | `Message::decode_datagram` |
| To find one IE without decoding the others | The module `framing` |
| To exchange requests and responses over UDP, with Tokio | `endpoint::Endpoint` |
| The same on your own socket, or without `std` | `node::Node` |

A message with an unknown or wrong IE still decodes. The IE is kept as octets,
and `check()` reports it. Decoding fails if the lengths do not fit the octets.

## Terms

| Term | Meaning |
|------|---------|
| UE | The phone |
| MME, AMF | The nodes that control phones, in a 4G core and in a 5G core |
| SGW, PGW | The gateways that carry the data of phones |
| TEID | A number that a node gives to a tunnel. Its peer writes it in each message |
| F-TEID | A TEID with the address of its node |
| Bearer, EBI | A connection for the data of a phone, and its number |
| QCI, priority level | The class of a bearer, and its rank when resources are short |
| APN | The name of the network that a phone connects to |
| RAT Type | The radio technology of the phone, such as E-UTRAN for 4G |
| NAS COUNT | The number of a protected message between the phone and the core |
| Cause | The IE that says whether a request was accepted, and why not |
| Instance | A number that tells apart two IEs of one type in a message |

## Build a message and check it

`new()` takes the mandatory IEs. Add other IEs with `with_` methods.
A Forward Relocation Request also requires one MM Context. Add the type
for the source network as in the [N26 example](#send-a-security-context-on-n26).

An IE with a single field, such as RAT Type, takes its value directly.
Call `check()` before `encode()` to find errors. The encoder also writes
malformed messages for tests.

This example builds a Create Session Request on S11 and asks the network
to allocate an IPv4 address. When both PDN Type and PDN Address Allocation
(PAA) are present, their PDN types must agree. On S2a and S2b, omit the
separate PDN Type. A receiver may ignore it (Table 7.2.1-1, Note 1), so
neither deviation supplies a Cause for a rejection.

The APN includes the network and operator identifiers (§8.6). Your application
selects it and supplies the conditional IEs for the procedure and interface
(Table 7.2.1-1).

```rust
use std::net::Ipv4Addr;

use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // An MME asks an SGW for a session. FTeid is the MME's end of the tunnel. The default
    // bearer has the ID 5, the QCI 9 and the priority level 8
    let mme = FTeid::ipv4(InterfaceType::S11MmeGtpC, 1, Ipv4Addr::new(10, 0, 0, 1));
    let qos = BearerLevelQualityOfService::new(9).with_priority_level(8);
    let bearer = BearerContextToBeCreatedInCreateSessionRequest::new(5, qos);
    let apn = Apn::new("internet.mnc093.mcc208.gprs")?;
    let phone = Uli::default().with_tai(Plmn::new("208", "93")?, 1);
    let mut request = CreateSessionRequest::new(RatTypeValue::Eutran, mme, apn, [bearer])
        .with_imsi(Imsi::new("208930000000001")?)
        .with_user_location_information(phone)
        .with_pdn_type(PdnTypeValue::Ipv4)
        .with_pdn_address_allocation(Paa::ipv4(Ipv4Addr::UNSPECIFIED));
    // TEID 0, because the SGW has not given one yet, and sequence number 2
    assert!(Message::tunnel(0, 2, request.clone()).check().is_empty());

    // Remove the RAT Type, which is mandatory
    request.clear_rat_type();
    let found = Message::tunnel(0, 2, request).check();
    let missing = "missing mandatory RAT Type (TS 29.274 7.7.6, \
                   answered with \"Mandatory IE missing\") at /gtpv2c/RAT Type";
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].to_string(), missing);
    assert_eq!(found[0].cause, Some(CauseValue::MandatoryIeMissing));

    // The SGW rejects the request. answer() is the Cause, with the type and the instance of
    // the RAT Type
    let cause = found[0].answer().ok_or("the receiver ignores the deviation")?;
    let response = Message::tunnel(1, 2, CreateSessionResponse::rejected(cause));
    assert!(response.check().is_empty());
    assert_eq!(response.to_string(), "Create Session Response (TEID 0x1, sequence 2)");
    Ok(())
}
```

For a request, use the first deviation with a Cause. A receiver can ignore
spare bits and unknown IEs. `check()` examines one message at a time and
leaves most procedure and interface conditions to your application.

## Read and change a message

Each IE has a method that returns it, or an error if it is missing or does not
decode. For an IE of one value, such as Recovery, the method returns the value,
here a `u8`. An IMSI and an APN print as text, and `text()` returns it. `set_`,
`push_` and `clear_` methods change a message.

```rust
use std::net::Ipv4Addr;

use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // An SGW accepts a session. It gives its address for signalling (S11) and its address
    // for the data of bearer 5 (S1-U)
    let sgw = Ipv4Addr::new(10, 0, 0, 2);
    let s1u = FTeid::ipv4(InterfaceType::S1uSgwGtpU, 0x2001, sgw);
    let created = BearerContextCreatedInCreateSessionResponse::new(5, CauseValue::RequestAccepted)
        .with_s1_u_sgw_f_teid(s1u);
    let response = CreateSessionResponse::new(CauseValue::RequestAccepted, [created])
        .with_sender_f_teid_for_control_plane(FTeid::ipv4(InterfaceType::S11S4SgwGtpC, 0x1001, sgw));
    let octets = Message::tunnel(1, 2, response).encode()?;

    // The MME reads the address for the data
    let mut message = Message::decode(&octets)?;
    assert_eq!(message.cause(), Some(CauseValue::RequestAccepted));
    let response = message.body::<CreateSessionResponse>()?;
    let s1u = response.bearer_contexts_created()?[0].s1_u_sgw_f_teid()?;
    assert_eq!((s1u.interface_type, s1u.teid), (InterfaceType::S1uSgwGtpU, 0x2001));

    // Change the message: another Cause, a second bearer, no address for signalling
    let response = message.body_mut::<CreateSessionResponse>()?;
    response.set_cause(CauseValue::RequestAcceptedPartially);
    let refused = BearerContextCreatedInCreateSessionResponse::new(6, CauseValue::NoResourcesAvailable);
    response.push_bearer_contexts_created(refused);
    response.clear_sender_f_teid_for_control_plane();
    let found: Vec<String> = message.check().iter().map(ToString::to_string).collect();
    assert_eq!(found, Vec::<String>::new());
    let encoded = message.encode()?;
    assert_eq!(Message::decode(&encoded)?, message);

    // An IE that is missing is an error
    let response = message.body_mut::<CreateSessionResponse>()?;
    response.clear_cause();
    let missing = response.cause().unwrap_err().to_string();
    assert_eq!(missing, "missing mandatory Cause in Create Session Response (Table 7.2.2-1)");
    Ok(())
}
```

## Edit a bearer without moving unknown IEs

Edit the typed message to keep interleaved IEs in wire order. A JSON tree
groups all entries from one row together.

```rust
use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wire = hex::decode(concat!(
        "4822001f0000000100000200", // Modify Bearer Request
        "5d0005004900010005",       // Bearer 5
        "f9000100a5",               // Unknown IE
        "5d0005004900010006",       // Bearer 6
    ))?;
    let mut message = Message::decode(&wire)?;
    let request = message.body_mut::<ModifyBearerRequest>()?;
    request.bearer_contexts_to_be_modified[1].set_eps_bearer_id(7);

    let mut out = Vec::with_capacity(wire.len());
    message.encode_into(&mut out)?;
    let last = wire.len() - 1;
    assert_eq!(out[..last], wire[..last]);
    assert_eq!(out[last], 7);
    Ok(())
}
```

## Read a piggybacked request

A Create Session Response can carry one Create Bearer Request.
A Create Bearer Response can then carry one Modify Bearer Request.
Process the response first. Discard the dedicated bearer request if the default
bearer setup failed (§7.7.0).

```rust
use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let accepted = CauseValue::RequestAccepted;
    let bearer = BearerContextInCreateBearerResponse::new(6, accepted);
    let response = CreateBearerResponse::new(accepted, [bearer]);
    let existing = BearerContextToBeModifiedInModifyBearerRequest::new(5);
    let request = ModifyBearerRequest::default().with_bearer_contexts_to_be_modified(existing);
    let pair = [Message::tunnel(1, 21, response), Message::tunnel(1, 32, request)];
    let mut wire = Vec::new();
    Message::encode_datagram(&pair, &mut wire)?;

    let parts = Message::decode_datagram(&wire);
    let [Ok(response), Ok(request)] = &parts[..] else {
        return Err("expected two messages".into());
    };
    assert_eq!((response.body.message_type(), response.header.sequence), (96, 21));
    assert_eq!((request.body.message_type(), request.header.sequence), (34, 32));

    // A truncated request leaves the response intact.
    wire.pop();
    let parts = Message::decode_datagram(&wire);
    assert!(parts[0].is_ok());
    assert!(parts[1].is_err());
    Ok(())
}
```

## Exchange requests on your own socket

A `Node` does the reliable delivery of clause 7.6, but no I/O. You give it the
datagrams that arrive and the current time. It gives you datagrams to send,
events, and the time at which to call it again. This needs the feature `node`.

| The node does | You do |
|---------------|--------|
| Assigns sequence numbers, and sends a request again if no response comes | Send and receive the datagrams |
| Answers a repeated request with the first answer | Answer each `Event::Request` with `respond()` |
| Answers Echo Requests, and rejects requests that do not decode | Check a message with `check()` |
| Reports a peer that restarted | Track the sessions and their TEIDs |

```rust
use std::net::SocketAddr;
use std::time::Duration;

use oxirush_gtpv2c::node::{Event, Node, NodeConfig};
use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mme_address: SocketAddr = "192.0.2.1:2123".parse()?;
    let sgw_address: SocketAddr = "192.0.2.2:2123".parse()?;
    // Each node has the restart counter that it sends in its Echo Responses
    let mut mme = Node::new(NodeConfig::new(4));
    let mut sgw = Node::new(NodeConfig::new(9));

    // The MME releases a session. The TEID of the SGW is 22. The node writes the
    // sequence number in place of the 0
    let release = DeleteSessionRequest::default().with_linked_eps_bearer_id(5);
    let id = mme.request(Duration::ZERO, sgw_address, Message::tunnel(22, 0, release))?;
    let sequence = mme.sequence(id).ok_or("no sequence number")?;
    let lost = mme.poll_transmit().ok_or("nothing to send")?;

    // The datagram gets lost. After 3 s the node sends it again
    let now = mme.poll_timeout().ok_or("no timer")?;
    assert_eq!(now, Duration::from_secs(3));
    mme.handle_timeout(now);
    let datagram = mme.poll_transmit().ok_or("nothing to send")?;
    assert_eq!(datagram, lost);

    // The SGW receives it, and has no such session. The answer has TEID 0 (§5.5.2)
    sgw.handle_datagram(now, mme_address, &datagram.octets);
    let Some(Event::Request { request, message }) = sgw.poll_event() else {
        return Err("expected a request".into());
    };
    let expected = format!("Delete Session Request (TEID 0x16, sequence {sequence})");
    assert_eq!(message.to_string(), expected);
    let unknown = DeleteSessionResponse::rejected(CauseValue::ContextNotFound);
    sgw.respond(now, &request, Message::tunnel(0, 0, unknown))?;

    // The MME receives the response of its request
    let answer = sgw.poll_transmit().ok_or("no answer")?;
    mme.handle_datagram(now, sgw_address, &answer.octets);
    let Some(Event::Response { request, message, .. }) = mme.poll_event() else {
        return Err("expected a response".into());
    };
    assert_eq!((request, message.cause()), (id, Some(CauseValue::ContextNotFound)));
    assert_eq!(mme.poll_timeout(), None);
    Ok(())
}
```

The documentation of the module `node` has a loop with a UDP socket. It also
says how to send commands, Context Acknowledges and piggybacked requests.

## Edit a message as JSON

This needs the feature `tree`. IEs have the names that the specification gives
them. In a path, `/gtpv2c` is the IEs of the message and `/header` its header. The
tree has the keys and the passwords of the message in clear.

```rust
use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let echo = Message::path(1, EchoRequest::new(5));
    let mut tree = echo.to_tree();
    let json = r#"{"message":"Echo Request","header":{"Sequence Number":1},"ies":{"Recovery":5}}"#;
    assert_eq!(tree.to_string(), json);

    // Read and change the restart counter.
    let recovery = "/gtpv2c/Recovery";
    assert_eq!(paths::select(&tree, recovery)?, [&tree!(5)]);
    paths::set(&mut tree, recovery, 6)?;
    let edited = Message::from_tree(&tree)?;
    assert_eq!(hex::encode(edited.encode()?), "40010009000001000300010006");
    Ok(())
}
```

## Send a security context on N26

During this 5G-to-4G handover, the AMF sends the UE’s security context to the
MME. This example uses synthetic data and shows only the context transfer.
Keep raw octets and JSON trees out of diagnostic logs.

Only a Forward Relocation Request on S10 can carry an old EPS security context.
Omit it on N26. An MME sender F-TEID alone cannot distinguish S10 from N26.

In a Forward Relocation Request, the AMF supplies a placeholder SGW
control F-TEID. In a Context Response, the old AMF omits both that field
and the SGW node name. In both messages the SGW user-plane F-TEID of
each bearer carries a zero address and a reserved TEID. The sender
chooses the reserved TEID (Tables 7.3.1-3 and 7.3.6-3).

```rust
use std::net::Ipv4Addr;

use oxirush_gtpv2c::identity::Rates;
use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Synthetic state for this example.
    let context = MmContextEpsSecurityContextQuadrupletsAndQuintuplets {
        ksi_asme: 1,
        used_nas_integrity: NasIntegrity::Eia2,
        used_nas_cipher: NasCipher::None,
        nas_downlink_count: 5,
        nas_uplink_count: 3,
        nh: Some(NextHop { ncc: 2, ..Default::default() }),
        subscribed_ue_ambr: Some(UeAmbr { uplink: 100_000, downlink: 200_000 }),
        ue_network_capability: Octets::from(&[0xf0, 0xf0, 0xc0, 0xc0]),
        ..Default::default()
    };
    let amf = FTeid::ipv4(InterfaceType::N26AmfGtpC, 0x1001, Ipv4Addr::new(10, 0, 0, 1));
    // The AMF uses a reserved TEID and a zero SGW address (Table 7.3.1-1).
    let sgw = FTeid::ipv4(InterfaceType::S11S4SgwGtpC, 0, Ipv4Addr::UNSPECIFIED);
    let pgw = Ipv4Addr::new(192, 0, 2, 3);
    let bearer = BearerContextInForwardRelocationRequest::new(
        5,
        FTeid::ipv4(InterfaceType::S1uSgwGtpU, 0, Ipv4Addr::UNSPECIFIED),
        BearerLevelQualityOfService::new(9).with_priority_level(8),
    )
    .with_pgw_s5_s8_ip_address_and_teid_for_user_plane(
        FTeid::ipv4(InterfaceType::S5S8PgwGtpU, 301, pgw),
    );
    let pdn = PdnConnectionInForwardRelocationRequest::new(
        Apn::new("internet.mnc093.mcc208.gprs")?,
        5,
        FTeid::ipv4(InterfaceType::S5S8PgwGtpC, 31, pgw),
        Ambr::new(Rates { uplink: 1000, downlink: 2000 })?,
    )
    .with_ipv4_address(Ipv4Addr::new(198, 51, 100, 11))
    .with_bearer_contexts(bearer);
    let request = ForwardRelocationRequest::new(amf)
        .with_mme_sgsn_amf_ue_eps_pdn_connections(pdn)
        .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(sgw)
        .with_s1_ap_cause(FCause::new([0, 0])) // radio network, unspecified
        .with_mme_sgsn_amf_ue_mm_context_eps(context);
    let octets = Message::tunnel(0, 7, request).encode()?;

    // The MME decodes the message and reads the context
    let message = Message::decode(&octets)?;
    assert!(message.check().is_empty());
    let request = message.body::<ForwardRelocationRequest>()?;
    let sender = request.sender_f_teid_for_control_plane()?;
    assert_eq!(sender.interface_type, InterfaceType::N26AmfGtpC);
    let context = request.mme_sgsn_amf_ue_mm_context_eps()?;
    assert!(context.old_security_context.is_none());
    let ncc = context.nh.map(|next| next.ncc);
    assert_eq!((context.ksi_asme, context.nas_downlink_count, ncc), (1, 5, Some(2)));
    assert_eq!(context.used_nas_integrity, NasIntegrity::Eia2);

    // `Debug` does not print the keys
    assert_eq!(format!("{:?}", context.kasme), "Key(32 octets)");
    Ok(())
}
```

## Limits

- A `Node` and an `Endpoint` have no sessions. They do not send Echo Requests by
  themselves.
- A `Node` does not support requests that an SGSN or MME forwards to another one
  (§4.2.2.2). Do not call `respond()` for a forwarded request: the answer would
  go to the node that forwarded it. A response from another address than the one
  that you asked is not matched, and your request ends with a timeout.
- The F-Container and other IEs remain opaque octets.
- An extended IE keeps type 254. Its value starts with the two extension
  octets (§8.2.1A). `RawIe` cannot encode a type above 255 directly.
- The crate was tested with messages of one core, Open5GS v2.8.0, and with the
  test messages of go-gtp. No AMF or MME has received its N26 messages yet.

## Performance

These historical results describe commit `86d46d2` and
[go-gtp](https://github.com/wmnsk/go-gtp) v0.8.12 on one 203-octet
Create Session Request. The Rust decoder reads typed values during decode.
Go defers many reads until the application requests a field.

| Operation | This crate | go-gtp v0.8.12 |
|---|---|---|
| `decode` | 0.77 µs | 3.20 µs |
| `decode`, then read its values | 0.81 µs | 3.58 µs |
| `decode_owned` | 0.77 µs | |
| `encode` | 0.56 µs | 4.51 µs |
| `encode_into`, which reuses a buffer | 0.54 µs | 4.35 µs |
| `check` | 1.4 µs | |

Medians of ten runs on one core of an Intel Xeon E5-2680 v4, in a virtual
machine, with Rust 1.100.0 and Go 1.27.4 (commit 86d46d2, 2026-12-19).
[`benches/README.md`](benches/README.md) has the other messages and says how to
run the benchmarks.

## Tests

```sh
cargo test --all-features
cargo run --example inspect -- 40010009000001000300010005
```

The second command prints the decoded messages and the deviations in a
datagram. It hides keys and passwords. Use only synthetic inputs on the
command line, where other processes may see the arguments.
[`tests/README.md`](tests/README.md) describes the tests.
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to contribute. To report a
vulnerability, see [SECURITY.md](SECURITY.md).

## License

Copyright 2026 Valentin D'Emmanuele. Licensed under the Apache License,
Version 2.0: see [LICENSE](LICENSE).

## Related crates

- [oxirush-utils](https://github.com/linouxis9/oxirush-utils) provides 3GPP identities and JSON trees.
- [oxirush-gtp-u](https://github.com/linouxis9/oxirush-gtp-u) implements GTP-U tunnels.
- [oxirush-pfcp](https://github.com/linouxis9/oxirush-pfcp) handles PFCP between control and user plane nodes.
