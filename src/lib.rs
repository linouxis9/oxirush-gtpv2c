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
//!     let octets = Message::path(1, EchoRequest::new(Recovery::new(5))).encode()?;
//!     assert_eq!(hex::encode(&octets), "40010009000001000300010005");
//!
//!     // The SGW decodes the message and reads its IE
//!     let message = Message::decode(&octets)?;
//!     assert_eq!(message.to_string(), "Echo Request (sequence 1)");
//!     assert_eq!(message.as_echo_request()?.recovery()?, 5);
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
//! | Read its IEs | `message.as_create_session_request()?.imsi()?`, and the same for every message and IE |
//! | Build a message | [`CreateSessionRequest::new`] and `with_` methods, then [`Message::tunnel`] or [`Message::path`] |
//! | Find what is wrong with a message | [`Message::check`] |
//! | Edit a message as JSON | [`Message::to_tree`], [`paths::set`], [`Message::from_tree`] |
//! | Read the IEs without decoding | [`framing`] |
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
#![cfg_attr(not(feature = "tree"), allow(rustdoc::broken_intra_doc_links))]

extern crate alloc;
#[cfg(test)]
extern crate std;

mod check;
mod enums;
mod fields;
pub mod framing;
mod header;
mod ie;
mod macros;
mod message;
mod mm_context;
#[cfg(feature = "tree")]
#[cfg_attr(docsrs, doc(cfg(feature = "tree")))]
pub mod paths;
mod registry;
mod table;
mod tft;
mod uli;
mod values;
mod values_hand;

use core::fmt;

pub use check::{Deviation, DeviationKind};
pub use enums::*;
pub use fields::*;
pub use header::Header;
pub use ie::{Codec, IeFault, IeType, OwnedRawIe, Placed, RawIe};
pub use message::{
    Body, MESSAGE_TYPES, Message, MessageTypeInfo, OwnedBody, OwnedMessage, is_initial,
    message_type_info,
};
pub use mm_context::{
    AccessRestriction, Key, Later, MmContextEpsSecurityContextQuadrupletsAndQuintuplets, NextHop,
    OldSecurityContext, OwnedLater, OwnedMmContextEpsSecurityContextQuadrupletsAndQuintuplets,
    OwnedQuadruplet, OwnedQuintuplet, Quadruplet, Quintuplet,
};
pub use oxirush_utils::fields::{Octets, OwnedOctets};
pub use oxirush_utils::tables::{Missing, WrongMessage};
pub use registry::*;
pub use table::{Interfaces, On, Presence, Repeat, Role, Row, Table};
pub use tft::{
    EpsBearerLevelTrafficFlowTemplate, OwnedEpsBearerLevelTrafficFlowTemplate, OwnedPacketFilter,
    OwnedTad, OwnedTftParameter, PacketFilter, Tad, TftParameter,
};
pub use uli::{Location, Uli};
pub use values::*;
// Explicit, as `fields::*` brings the field kind of the same name to the root of the crate.
pub use values::{Fqdn, OwnedFqdn};
pub use values_hand::{Cause, FqCsid, NodeId, OffendingIe, Paa};

/// JSON trees, from oxirush-utils: [`tree::Value`], and the macro `tree!` that creates
/// one.
///
/// [`paths`] reads and edits the tree of a message.
#[cfg(feature = "tree")]
#[cfg_attr(docsrs, doc(cfg(feature = "tree")))]
pub use oxirush_utils::tree;

/// The examples of the README, as documentation tests.
#[cfg(all(doctest, feature = "tree"))]
#[doc = include_str!("../README.md")]
struct Readme;

/// The protocol, for the traits of oxirush-utils.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gtpv2c;

impl oxirush_utils::tables::Protocol for Gtpv2c {
    type Key = (u16, u8);
    type Raw<'a> = RawIe<'a>;
    type Error = Error;
    type Interfaces = Interfaces;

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
        !content.is_empty() && octet <= 0x0f && ie_type != 255
    }

    fn holds_secret(ie_type: u16) -> bool {
        ie::holds_secret(ie_type)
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
    /// A receiver discards the message. If the Message Length of a request is too small, it
    /// answers with the Cause "Invalid Length" (§7.7.3).
    MessageLength {
        /// The header.
        header: Header,
        /// The message type.
        message_type: u8,
        /// The Message Length.
        length: u16,
        /// The number of octets after the first four.
        available: usize,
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
    /// The message does not have the IE that you read, for example with `rat_type()`.
    Missing(oxirush_utils::tables::Missing),
    /// The message has another type than the one that you ask for, for example with
    /// `as_create_session_response()`.
    WrongMessage(oxirush_utils::tables::WrongMessage),
    /// The text is not valid for the field, for example an IMSI with a letter or an APN with
    /// an empty label.
    FieldValue {
        /// The IE type.
        ie: &'static str,
        /// The field.
        field: &'static str,
    },
    /// The value of a field is too long to encode.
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

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::TooShort { octets } => {
                write!(f, "{octets} octets are fewer than a GTPv2-C header")
            }
            Self::MessageLength {
                length, available, ..
            } => write!(
                f,
                "the Message Length is {length}, and {available} octets follow the first four (TS 29.274 7.7.3)"
            ),
            Self::Ies { fault, .. } => write!(
                f,
                "the IEs do not fit the message: {fault} (TS 29.274 7.7.7)"
            ),
            Self::HeaderField { field, value } => {
                write!(
                    f,
                    "{value} is more than the bits of the {field} hold (TS 29.274 5.5.1)"
                )
            }
            Self::TooLong { ie_type, length } => {
                write!(
                    f,
                    "{length} octets of IE type {ie_type} are more than a Length says"
                )
            }
            Self::MessageTooLong {
                message_type,
                length,
            } => write!(
                f,
                "{length} octets of message type {message_type} are more than a Message Length says (TS 29.274 5.5.1)"
            ),
            Self::Missing(missing) => write!(f, "{missing}"),
            Self::WrongMessage(wrong) => write!(f, "{wrong}"),
            Self::FieldValue { ie, field } => write!(f, "the text is no {field} of {ie}"),
            Self::FieldLength { ie, field } => {
                write!(f, "{field} of {ie} is longer than its length can say")
            }
            Self::Inconsistent { ie, field, clause } => write!(
                f,
                "{field} of {ie} disagrees with its flags or its other fields (TS 29.274 {clause})"
            ),
        }
    }
}

impl core::error::Error for Error {}

impl From<oxirush_utils::tables::WrongMessage> for Error {
    fn from(wrong: oxirush_utils::tables::WrongMessage) -> Self {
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
