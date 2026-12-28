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

//! Encodes, decodes and checks GTPv2-C messages (3GPP TS 29.274 V19.6.0).
//!
//! GTPv2-C is the control protocol between the MME, the SGW and the PGW of a 4G core. An
//! MME and an AMF also use it on N26, when a phone moves between 4G and 5G. A message has
//! a header and information elements (IEs). An IE has a type, an instance and a value.
//!
//! # Examples
//!
//! ```rust
//! use oxirush_gtpv2c::*;
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // An MME asks an SGW whether it is alive
//!     let octets = Message::path(1, EchoRequest::new(5)).encode()?;
//!     assert_eq!(hex::encode(&octets), "40010009000001000300010005");
//!
//!     // The SGW decodes the message and reads its IE
//!     let message = Message::decode(&octets)?;
//!     assert_eq!(message.to_string(), "Echo Request (sequence 1)");
//!     assert_eq!(message.body::<EchoRequest>()?.recovery()?, 5);
//!     Ok(())
//! }
//! ```
//!
//! The [README](https://github.com/linouxis9/oxirush-gtpv2c#readme) has more examples.
//!
//! # Where to start
//!
//! | To | Use |
//! |----|-----|
//! | Decode a message | [`Message::decode`], or [`Message::decode_owned`] to keep it |
//! | Read its IEs | `message.body::<CreateSessionRequest>()?.imsi()?`, and the same for every message and IE |
//! | Build a message | [`CreateSessionRequest::new`] and `with_` methods, then [`Message::tunnel`] or [`Message::path`] |
//! | Run a GTPv2-C node on a UDP socket, with Tokio | [`endpoint`], with the feature `endpoint` |
//! | Run a GTPv2-C node with your own sockets and timers | [`node`], with the feature `node` |
//! | Find what is wrong with a message | [`Message::check`] |
//! | Edit a message as JSON | [`Message::to_tree`], [`paths::set`], [`Message::from_tree`] |
//! | Read the IEs without decoding | [`framing`] |
//! | Look up an IE type or the table of a message | [`table`] |
//!
//! # Unknown IEs
//!
//! A decoded message encodes back to the same octets. An IE that is not in the table of
//! its message, or that does not decode, is kept as octets ([`RawIe`]).
//! [`Message::check`] reports it.
//!
//! # The OxiRush family
//! - [oxirush-utils](https://docs.rs/oxirush-utils): 3GPP identities and JSON trees.
//! - [oxirush-aper](https://docs.rs/oxirush-aper): the aligned PER codec of NGAP and S1AP.
//! - [oxirush-nas](https://docs.rs/oxirush-nas): the NAS messages of 5G and 4G.
//! - [oxirush-security](https://docs.rs/oxirush-security): NAS security, AKA and key derivation.
//! - [oxirush-ngap](https://docs.rs/oxirush-ngap): NGAP, between a gNB and an AMF.
//! - [oxirush-s1ap](https://docs.rs/oxirush-s1ap): S1AP, between an eNB and an MME.
//! - [oxirush-gtp-u](https://docs.rs/oxirush-gtp-u): GTP-U tunnels and a test UPF.
//! - [oxirush-pfcp](https://docs.rs/oxirush-pfcp): PFCP, between an SMF and a UPF.
//! - [oxirush-sctp](https://docs.rs/oxirush-sctp): SCTP sockets for NGAP and S1AP.

#![no_std]
#![deny(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(
    not(all(feature = "tree", feature = "endpoint")),
    allow(rustdoc::broken_intra_doc_links)
)]

extern crate alloc;
#[cfg(any(test, feature = "endpoint"))]
extern crate std;

mod check;
#[cfg(feature = "endpoint")]
#[cfg_attr(docsrs, doc(cfg(feature = "endpoint")))]
pub mod endpoint;
mod enums;
mod fields;
pub mod framing;
mod header;
mod ie;
mod macros;
mod message;
mod mm_context;
#[cfg(feature = "node")]
#[cfg_attr(docsrs, doc(cfg(feature = "node")))]
pub mod node;
#[cfg(feature = "tree")]
#[cfg_attr(docsrs, doc(cfg(feature = "tree")))]
pub mod paths;
mod registry;
pub mod table;
mod tft;
mod uli;
mod values;
mod values_hand;

use alloc::boxed::Box;
use core::fmt;

pub use check::{Deviation, DeviationKind};
pub use enums::*;
pub use fields::*;
pub use header::Header;
pub use ie::{Codec, IeFault, OwnedRawIe, RawIe};
#[doc(hidden)]
pub use ie::{IeType, Placed};
pub use message::{Body, Message, OwnedBody, OwnedMessage, is_initial};
pub use mm_context::{
    AccessRestriction, Key, MmContextEpsSecurityContextQuadrupletsAndQuintuplets,
    MmContextLaterFields, NextHop, OldSecurityContext,
    OwnedMmContextEpsSecurityContextQuadrupletsAndQuintuplets, OwnedMmContextLaterFields,
    OwnedQuadruplet, OwnedQuintuplet, Quadruplet, Quintuplet, UeAmbr,
};
pub use oxirush_utils::fields::{Octets, OwnedOctets};
pub use oxirush_utils::message::{MessageBody, WrongMessage};
pub use oxirush_utils::tables::Missing;
pub use registry::*;
pub use tft::{
    EpsBearerLevelTrafficFlowTemplate, OwnedEpsBearerLevelTrafficFlowTemplate, OwnedPacketFilter,
    OwnedTad, OwnedTftParameter, PacketFilter, Tad, TftParameter,
};
pub use uli::{Location, LocationKind, Uli};
pub use values::*;
// Explicit, as `fields::*` brings field kinds of the same names to the root of the crate.
pub use values::{Fqdn, OwnedFqdn};
pub use values_hand::{Cause, FqCsid, IntegerNumber, IpAddress, NodeId, OffendingIe, Paa, PlmnId};

pub use oxirush_utils::identity;

#[cfg(feature = "tree")]
#[cfg_attr(docsrs, doc(cfg(feature = "tree")))]
pub use oxirush_utils::tree;

/// The examples of the README, as documentation tests.
#[cfg(all(doctest, feature = "tree", feature = "endpoint"))]
#[doc = include_str!("../README.md")]
struct Readme;

/// The protocol, for the traits of oxirush-utils.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gtpv2c;

impl oxirush_utils::tables::Protocol for Gtpv2c {
    type Key = (u16, u8);
    type Raw<'a> = RawIe<'a>;
    type Error = Error;
    type Interfaces = table::Interfaces;

    const HEADER: usize = 4;
    const ROOT: &'static str = "/gtpv2c";

    #[inline]
    fn next_ie<'a>(octets: &mut &'a [u8]) -> Result<((u16, u8), &'a [u8]), IeFault> {
        framing::next_ie(octets)
    }

    #[inline]
    fn write_header(key: (u16, u8), ie: &mut [u8]) -> Result<(), Error> {
        ie::write_header(key, ie)
    }

    #[inline]
    fn placeable((ie_type, octet): (u16, u8), content: &[u8]) -> bool {
        // A UE Usage Type (187) of no octets says that the subscriber has none (Table 7.3.9-1)
        let empty = content.is_empty() && ie_type != 187;
        !empty && octet <= 0x0f && ie_type != 255
    }

    // The receiver ignores bits 8 to 5 of octet 4 (§8.1)
    #[inline]
    fn row_key((ie_type, octet): (u16, u8)) -> (u16, u8) {
        (ie_type, octet & 0x0f)
    }
}

/// Why a message does not decode or encode, or does not have what you ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The octets are fewer than a header.
    TooShort {
        /// The number of octets.
        octets: usize,
    },
    /// The Message Length is not the length of the octets.
    ///
    /// A receiver discards a response. It answers a request with the Cause "Invalid length",
    /// except for an Echo Request, whose response has no Cause (§7.7.3). For a request that
    /// follows a response in one datagram, the Cause is
    /// [`InvalidOverallLength`](CauseValue::InvalidOverallLength).
    ///
    /// Look at `header.version` first: a message of GTPv1 gives this error too, and the
    /// receiver discards it (§7.7.2).
    MessageLength {
        /// The header.
        header: Header,
        /// The message type.
        message_type: u8,
        /// The Message Length.
        length: u16,
        /// The number of octets after the first four.
        available: usize,
        /// The preceding response type for a piggybacked request.
        carrier: Option<u8>,
    },
    /// An IE is longer than the rest of the message.
    Ies {
        /// The header.
        header: Header,
        /// The message type.
        message_type: u8,
        /// The IE and what is wrong with it.
        fault: IeFault,
    },
    /// The content of an IE is too long to encode.
    TooLong {
        /// The IE type.
        ie_type: u16,
        /// The length of the content.
        length: usize,
    },
    /// The message is too long to encode.
    MessageTooLong {
        /// The message type.
        message_type: u8,
        /// The number of octets after the first four.
        length: usize,
    },
    /// The value of a header field is too large to encode.
    HeaderField {
        /// The field.
        field: &'static str,
        /// The value.
        value: u64,
    },
    /// The message does not have the IE that you read, for example with `rat_type()`, or the
    /// IE does not decode.
    Missing(oxirush_utils::tables::Missing),
    /// The message has another type than the one that you ask for, for example with
    /// `body::<CreateSessionResponse>()`.
    WrongMessage(oxirush_utils::message::WrongMessage),
    /// The text is not valid for the IE, for example an IMSI with a letter or an APN with an
    /// empty label.
    FieldValue {
        /// The IE type.
        ie: &'static str,
        /// What the text must be.
        expected: &'static str,
        /// The text.
        found: Box<str>,
    },
    /// The value of a field is too large to encode.
    FieldLength {
        /// The IE type.
        ie: &'static str,
        /// The field.
        field: &'static str,
    },
    /// The value would decode as another value.
    ///
    /// For example, a field is present and the flag that announces it is not set.
    Inconsistent {
        /// The IE type.
        ie: &'static str,
        /// The field.
        field: &'static str,
        /// The clause.
        clause: &'static str,
    },
}

impl Error {
    /// Returns the Cause of the answer to a message that does not decode (§7.7.3, §7.7.7).
    ///
    /// A wrong overall length in a piggybacked pair gives Cause 105.
    /// A single message or IE length error gives Cause 67.
    /// Returns `None` if the receiver discards the message or answers without a Cause.
    pub fn answer(&self) -> Option<Cause> {
        match self {
            Self::MessageLength {
                header,
                message_type,
                ..
            }
            | Self::Ies {
                header,
                message_type,
                ..
            } if header.version != 2 || !message::answered(*message_type) => None,
            Self::MessageLength {
                carrier: Some(response),
                message_type,
                ..
            } if message::request_after(*response) == Some(*message_type) => {
                Some(Cause::new(CauseValue::InvalidOverallLength))
            }
            Self::Ies {
                fault:
                    IeFault::Length {
                        key: (ie_type, instance),
                        ..
                    },
                ..
            } => {
                let ie = OffendingIe::new(u8::try_from(*ie_type).ok()?, *instance);
                Some(Cause::new(CauseValue::InvalidLength).with_offending_ie(ie))
            }
            Self::MessageLength { .. } | Self::Ies { .. } => {
                Some(Cause::new(CauseValue::InvalidLength))
            }
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::TooShort { octets } => {
                write!(f, "invalid message header: only {octets} octets")
            }
            Self::MessageLength {
                length, available, ..
            } => write!(
                f,
                "invalid Message Length {length}: {available} octets follow the first 4"
            ),
            Self::Ies { fault, .. } => write!(f, "{fault}"),
            Self::HeaderField { field, value } => {
                write!(f, "invalid {field}: {value} is too large")
            }
            Self::TooLong { ie_type, length } => {
                write!(
                    f,
                    "IE type {ie_type} too long: expected at most 65535 octets, found {length}"
                )
            }
            Self::MessageTooLong {
                message_type,
                length,
            } => write!(
                f,
                "message type {message_type} too long: expected at most 65535 octets after the first 4, found {length}"
            ),
            Self::Missing(missing) => write!(f, "{missing}"),
            Self::WrongMessage(wrong) => write!(f, "{wrong}"),
            Self::FieldValue {
                ie,
                expected,
                found,
            } => write!(f, "invalid {ie}: expected {expected}, found {found:?}"),
            Self::FieldLength { ie, field } if ie == field => {
                write!(f, "invalid {ie}: too large to encode")
            }
            Self::FieldLength { ie, field } => {
                write!(f, "invalid {ie}: {field} is too large to encode")
            }
            Self::Inconsistent { ie, field, clause } => write!(
                f,
                "invalid {ie}: {field} does not match its flags or other fields (TS 29.274 {clause})"
            ),
        }
    }
}

impl core::error::Error for Error {}

impl From<oxirush_utils::message::WrongMessage> for Error {
    fn from(wrong: oxirush_utils::message::WrongMessage) -> Self {
        Self::WrongMessage(wrong)
    }
}

impl From<oxirush_utils::tables::Missing> for Error {
    fn from(missing: oxirush_utils::tables::Missing) -> Self {
        Self::Missing(missing)
    }
}

impl From<fields::FieldError> for Error {
    fn from(error: fields::FieldError) -> Self {
        fields::field_error(error)
    }
}
