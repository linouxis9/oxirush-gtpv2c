# oxirush-gtpv2c

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

Encode, decode and check GTPv2-C messages in Rust (3GPP TS 29.274 V19.6.0).

- Every message of the specification, as a Rust struct. A decoded message
  encodes back to the same octets.
- A check that says what is wrong with a message, and how to answer it.
- Messages as JSON trees, which you can edit by path.
- `no_std` with `alloc`, and no `unsafe` code.

GTPv2-C is the control protocol of a 4G core. The MME, the SGW and the PGW use
it to create sessions for phones. A 4G and a 5G core use it on the N26
interface when a phone moves between them. A message consists of *information
elements* (IEs), such as the IMSI of the subscriber.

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
    assert_eq!(message.as_echo_request()?.recovery()?, 5);

    // The SGW answers with the same sequence number, and its own restart counter
    let response = Message::path(message.header.sequence, EchoResponse::new(9));
    assert_eq!(hex::encode(response.encode()?), "40020009000001000300010009");
    Ok(())
}
```

## Installation

The crate is not on crates.io yet. Use the repository:

```toml
[dependencies]
oxirush-gtpv2c = { git = "https://github.com/linouxis9/oxirush-gtpv2c", features = ["tree"] }
hex = "0.4" # for the examples on this page
```

| Feature | Adds |
|---------|------|
| `tree` | Messages as JSON trees, and paths to read and edit them |

No feature is enabled by default. The minimum supported Rust version is 1.88.
`cargo doc --open -p oxirush-gtpv2c` shows the API.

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

## Which function decodes

| You want | Use |
|----------|-----|
| To read a message and drop it | `Message::decode`, which borrows from the buffer |
| To keep a message | `Message::decode_owned`, which copies |
| To keep some of the messages | `Message::decode`, then `into_owned()` for those |
| To read a datagram that can have several messages | `Message::decode_datagram` |
| To find one IE without decoding the others | The module `framing` |

A message with an unknown or wrong IE still decodes. The IE is kept as octets,
and `check()` reports it. Decoding fails if the lengths do not fit the octets.

## Build a message and check it

`new()` takes the mandatory IEs. `with_` methods add the others. An IE of one
value, such as the EPS Bearer ID or the RAT Type, takes the value itself.
`encode()` does not check a message: call `check()` first. It returns what is
wrong, with the Cause for the answer.

```rust
use std::net::Ipv4Addr;

use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // An MME asks an SGW for a session. FTeid is the MME's end of the tunnel. The default
    // bearer has the ID 5, the QCI 9 and the priority level 8
    let mme = FTeid::ipv4(InterfaceType::S11MmeGtpC, 1, Ipv4Addr::new(10, 0, 0, 1));
    let qos = BearerLevelQualityOfService::new(9, 8);
    let bearer = BearerContextToBeCreatedInCreateSessionRequest::new(5, qos);
    let apn = Apn::new("internet.mnc093.mcc208.gprs")?;
    let phone = Uli::default().with_tai(Plmn::new("208", "93")?, 1);
    let mut request = CreateSessionRequest::new(RatTypeValue::Eutran, mme, apn, [bearer])
        .with_imsi(Imsi::new("208930000000001")?)
        .with_user_location_information(phone)
        .with_pdn_type(PdnTypeValue::Ipv4);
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
    let cause = found[0].answer().unwrap();
    let response = Message::tunnel(1, 2, CreateSessionResponse::rejected(cause));
    assert!(response.check().is_empty());
    assert_eq!(response.to_string(), "Create Session Response (TEID 0x1, sequence 2)");
    Ok(())
}
```

If several things are wrong, the one to answer comes first. `check()` looks at
one message only. It does not know when most conditional IEs are required, and it
does not look into IEs that the crate keeps as octets.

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
    let response = message.as_create_session_response()?;
    let s1u = response.bearer_contexts_created()?[0].s1_u_sgw_f_teid()?;
    assert_eq!((s1u.interface_type, s1u.teid), (InterfaceType::S1uSgwGtpU, 0x2001));

    // Change the message: another Cause, a second bearer, no address for signalling
    let response = message.as_create_session_response_mut()?;
    response.set_cause(CauseValue::RequestAcceptedPartially);
    let refused = BearerContextCreatedInCreateSessionResponse::new(6, CauseValue::NoResourcesAvailable);
    response.push_bearer_contexts_created(refused);
    response.clear_sender_f_teid_for_control_plane();
    let found: Vec<String> = message.check().iter().map(ToString::to_string).collect();
    assert_eq!(found, Vec::<String>::new());
    let encoded = message.encode()?;
    assert_eq!(Message::decode(&encoded)?, message);

    // An IE that is missing is an error
    let response = message.as_create_session_response_mut()?;
    response.clear_cause();
    let missing = response.cause().unwrap_err().to_string();
    assert_eq!(missing, "missing mandatory Cause in Create Session Response (Table 7.2.2-1)");
    Ok(())
}
```

## Receive messages

GTPv2-C uses UDP port 2123. A decoded message borrows from the buffer. Call
`into_owned()` to keep it after the next datagram.

```rust
use std::net::UdpSocket;

use oxirush_gtpv2c::*;

/// The answer of an SGW to a datagram, or `None` if there is none.
fn answer(datagram: &[u8]) -> Option<OwnedMessage> {
    // A later version of GTP gets a Version Not Supported Indication
    if datagram.first()? >> 5 > 2 {
        return Some(Message::path(0, VersionNotSupportedIndication::default()));
    }
    let message = match Message::decode(datagram) {
        Ok(message) => message,
        Err(error) => {
            // A Create Session Request (type 32) that does not decode gets a Cause too
            let cause = error.answer()?;
            let (Error::Ies { header, message_type: 32, .. }
            | Error::MessageLength { header, message_type: 32, .. }) = error
            else {
                return None;
            };
            let rejection = CreateSessionResponse::rejected(cause);
            return Some(Message::tunnel(0, header.sequence, rejection));
        }
    };
    let sequence = message.header.sequence;
    if message.as_echo_request().is_ok() {
        return Some(Message::path(sequence, EchoResponse::new(9)));
    }
    let request = message.as_create_session_request().ok()?;
    let mme = request.sender_f_teid_for_control_plane().map_or(0, |mme| mme.teid);
    // Reject a wrong request with its Cause, and any other because this SGW has no resources
    let wrong = message.check().first().and_then(Deviation::answer);
    let cause = wrong.unwrap_or(CauseValue::NoResourcesAvailable.into());
    Some(Message::tunnel(mme, sequence, CreateSessionResponse::rejected(cause)))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // An MME sends an Echo Request, a datagram that is no message, and a request without IEs
    let sgw = UdpSocket::bind("127.0.0.1:0")?;
    let mme = UdpSocket::bind("127.0.0.1:0")?;
    let echo = Message::path(1, EchoRequest::new(5)).encode()?;
    let request = Message::tunnel(0, 2, CreateSessionRequest::default()).encode()?;
    for datagram in [&echo[..], b"GTP", &request] {
        mme.send_to(datagram, sgw.local_addr()?)?;
    }

    // The SGW answers the two messages, and ignores the other datagram
    let mut buffer = vec![0; 65_535];
    for _ in 0..3 {
        let (length, peer) = sgw.recv_from(&mut buffer)?;
        if let Some(message) = answer(&buffer[..length]) {
            sgw.send_to(&message.encode()?, peer)?;
        }
    }
    let (length, _) = mme.recv_from(&mut buffer)?;
    assert_eq!(Message::decode(&buffer[..length])?.to_string(), "Echo Response (sequence 1)");
    let (length, _) = mme.recv_from(&mut buffer)?;
    assert_eq!(Message::decode(&buffer[..length])?.cause(), Some(CauseValue::MandatoryIeMissing));
    Ok(())
}
```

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

    // Change the restart counter
    paths::set(&mut tree, "/gtpv2c/Recovery", 6)?;
    let edited = Message::from_tree(&tree)?;
    assert_eq!(hex::encode(edited.encode()?), "40010009000001000300010006");
    Ok(())
}
```

## Send a security context on N26

When a phone moves from 5G to 4G, the AMF sends its keys to the MME.

```rust
use std::net::Ipv4Addr;

use oxirush_gtpv2c::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The security of the UE: its algorithms, its NAS COUNTs and its keys
    let context = MmContextEpsSecurityContextQuadrupletsAndQuintuplets {
        ksi_asme: 1,
        used_nas_integrity: NasIntegrity::Eia2,
        used_nas_cipher: NasCipher::None,
        nas_downlink_count: 5,
        nas_uplink_count: 3,
        kasme: Key([0x11; 32]),
        nh: Some(NextHop { nh: Key([0x22; 32]), ncc: 2, ..Default::default() }),
        subscribed_ue_ambr: Some(UeAmbr { uplink: 100_000, downlink: 200_000 }),
        ue_network_capability: Octets::from(&[0xf0, 0xf0, 0xc0, 0xc0]),
        ..Default::default()
    };
    let amf = FTeid::ipv4(InterfaceType::N26AmfGtpC, 0x1001, Ipv4Addr::new(10, 0, 0, 1));
    // new() does not take the MM Context, which is mandatory too: it has a method for each type
    let request = ForwardRelocationRequest::new(amf).with_mme_sgsn_amf_ue_mm_context_eps(context);
    let octets = Message::tunnel(0, 7, request).encode()?;

    // The MME decodes the message and reads the context
    let message = Message::decode(&octets)?;
    assert!(message.check().is_empty());
    let context = message.as_forward_relocation_request()?.mme_sgsn_amf_ue_mm_context_eps()?;
    let ncc = context.nh.map(|next| next.ncc);
    assert_eq!((context.ksi_asme, context.nas_downlink_count, ncc), (1, 5, Some(2)));
    assert_eq!(context.used_nas_integrity, NasIntegrity::Eia2);

    // `Debug` does not print the keys
    assert_eq!(format!("{:?}", context.kasme), "Key(32 octets)");
    assert!(!format!("{message:?}").contains("17, 17"));
    Ok(())
}
```

## Limits

- This is a codec. It does not send messages again, and has no timers. You
  choose the sequence numbers and the TEIDs.
- Most IE types are kept as octets, such as the GUTI and the F-Container. Their
  documentation says so.
- The crate was tested with messages of one core, Open5GS v2.8.0, and with the
  test messages of go-gtp. No AMF or MME has received its N26 messages yet.

## Performance

A Create Session Request of 203 octets, against
[go-gtp](https://github.com/wmnsk/go-gtp) v0.8.12:

| Operation | This crate | go-gtp v0.8.12 |
|---|---|---|
| `decode` | 0.77 µs | 4.1× slower |
| `decode`, then read its values | 0.81 µs | 4.4× slower |
| `decode_owned` | 0.77 µs | |
| `encode` | 0.56 µs | 8.0× slower |
| `encode_into`, which reuses a buffer | 0.54 µs | 8.0× slower |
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

## The OxiRush family

- [oxirush-utils](https://github.com/linouxis9/oxirush-utils): 3GPP identities and JSON trees.
- [oxirush-aper](https://github.com/linouxis9/oxirush-aper): the aligned PER codec of NGAP and S1AP.
- [oxirush-nas](https://github.com/linouxis9/oxirush-nas): the NAS messages of 5G and 4G.
- [oxirush-security](https://github.com/linouxis9/oxirush-security): NAS security, AKA and key derivation.
- [oxirush-ngap](https://github.com/linouxis9/oxirush-ngap): NGAP, between a gNB and an AMF.
- [oxirush-s1ap](https://github.com/linouxis9/oxirush-s1ap): S1AP, between an eNB and an MME.
- [oxirush-gtp-u](https://github.com/linouxis9/oxirush-gtp-u): GTP-U tunnels and a test UPF.
- [oxirush-pfcp](https://github.com/linouxis9/oxirush-pfcp): PFCP, between an SMF and a UPF.
- [oxirush-sctp](https://github.com/linouxis9/oxirush-sctp): SCTP sockets for NGAP and S1AP.

## License

Copyright 2026 Valentin D'Emmanuele. Licensed under the Apache License,
Version 2.0: see [LICENSE](LICENSE).
