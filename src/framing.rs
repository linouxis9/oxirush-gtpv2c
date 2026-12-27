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

//! Splits a message into its IEs, without decoding them.
//!
//! It copies nothing. Use it to find one IE quickly, or to read a message that breaks the
//! specification.
//!
//! # Examples
//!
//! ```
//! use oxirush_gtpv2c::framing;
//!
//! // An Echo Request: its Recovery, of instance 0
//! let octets = [0x40, 0x01, 0x00, 0x09, 0x00, 0x00, 0x01, 0x00, 0x03, 0x00, 0x01, 0x00, 0x05];
//! let (header, message_type, ies) = framing::message_ies(&octets)?;
//! assert_eq!((header.sequence, message_type), (1, 1));
//! let recovery = ies.map(Result::unwrap).find(|ie| ie.ie_type == 3).unwrap();
//! assert_eq!((recovery.instance, recovery.value), (0, &[5][..]));
//! # Ok::<(), oxirush_gtpv2c::Error>(())
//! ```

use core::fmt;

use crate::header::Header;
use crate::ie::IeFault;
use crate::{Deviation, DeviationKind, Error};

/// An IE as a slice of the message. `Debug` prints the number of octets, not the octets, of an
/// IE that can hold a key or a password, and of an unknown IE.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct IeSlice<'a> {
    /// The type from the first octet. For type 254, [`value`](Self::value) includes the extension (§8.2.1A).
    pub ie_type: u16,
    /// The Length of the IE.
    pub length: u16,
    /// The instance.
    pub instance: u8,
    /// The spare bits of octet 4.
    pub spare: u8,
    /// The content of the IE.
    pub value: &'a [u8],
}

impl fmt::Debug for IeSlice<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("IeSlice");
        debug
            .field("ie_type", &self.ie_type)
            .field("length", &self.length)
            .field("instance", &self.instance)
            .field("spare", &self.spare);
        match crate::ie::can_hold_secret(self.ie_type) {
            true => debug.field("value", &format_args!("{} octets", self.value.len())),
            false => debug.field("value", &self.value),
        };
        debug.finish()
    }
}

impl<'a> IeSlice<'a> {
    /// Returns the IEs of a grouped IE.
    pub fn ies(&self) -> Ies<'a> {
        ies(self.value)
    }
}

/// An iterator over the IEs of a message or a grouped IE. It ends after the first error.
#[derive(Clone)]
pub struct Ies<'a> {
    rest: &'a [u8],
}

impl fmt::Debug for Ies<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ies({} octets)", self.rest.len())
    }
}

/// Returns the IEs of `octets`: a message without its header, or the content of a grouped
/// IE.
pub fn ies(octets: &[u8]) -> Ies<'_> {
    Ies { rest: octets }
}

/// Returns the header, the message type and the IEs of the first message of `octets`.
///
/// # Errors
///
/// - [`Error::TooShort`]: there are fewer octets than a header.
/// - [`Error::MessageLength`]: the Message Length is longer than `octets`, or shorter
///   than the header.
pub fn message_ies(octets: &[u8]) -> Result<(Header, u8, Ies<'_>), Error> {
    let (header, message_type, length) = Header::decode(octets).ok_or(Error::TooShort {
        octets: octets.len(),
    })?;
    let end = 4 + usize::from(length);
    match octets.get(header.encoded_len()..end) {
        Some(content) => Ok((header, message_type, ies(content))),
        _ => Err(Error::MessageLength {
            header,
            message_type,
            length,
            available: octets.len() - 4,
            carrier: None,
        }),
    }
}

/// Checks the P flags and message types of a datagram (§5.5.1).
///
/// A Create Session Response can carry one Create Bearer Request.
/// A Create Bearer Response can carry one Modify Bearer Request.
/// Use [`Message::decode_datagram`](crate::Message::decode_datagram) for lengths and IE errors.
///
/// # Examples
///
/// The two headers name a valid pair, but the Create Bearer Request claims one
/// more octet than the datagram contains (§7.7.3).
///
/// ```
/// use oxirush_gtpv2c::{Cause, CauseValue, Message, framing};
///
/// let wire = [
///     0x58, 33, 0, 8, 0, 0, 0, 1, 0, 0, 1, 0, // Create Session Response
///     0x48, 95, 0, 9, 0, 0, 0, 1, 0, 0, 2, 0, // Create Bearer Request
/// ];
/// assert_eq!(framing::check_piggyback(&wire), None);
/// let parts = Message::decode_datagram(&wire);
/// assert!(parts[0].is_ok());
/// let error = parts[1].as_ref().unwrap_err();
/// assert_eq!(error.answer(), Some(Cause::new(CauseValue::InvalidOverallLength)));
/// ```
pub fn check_piggyback(octets: &[u8]) -> Option<Deviation> {
    let (header, response, length) = Header::decode(octets)?;
    if !header.piggybacked {
        return None;
    }
    let report = |rule| {
        Some(Deviation::new(
            "/header/P",
            "5.5.1",
            DeviationKind::Rule(rule),
        ))
    };
    let Some(expected) = crate::message::request_after(response) else {
        return report("unexpected P flag: this message cannot carry a request");
    };
    let end = 4 + usize::from(length);
    if end < header.encoded_len() {
        return None; // The first Message Length is invalid.
    }
    let Some((next, request, _)) = octets.get(end..).and_then(Header::decode) else {
        return report("missing piggybacked request");
    };
    if next.piggybacked {
        return report("unexpected P flag in the second message");
    }
    if next.version != 2 || request != expected {
        return report(match expected {
            95 => "expected a piggybacked Create Bearer Request",
            _ => "expected a piggybacked Modify Bearer Request",
        });
    }
    None
}

/// Takes the first IE off `octets`, which are not empty.
#[inline]
pub(crate) fn next_ie<'a>(octets: &mut &'a [u8]) -> Result<((u16, u8), &'a [u8]), IeFault> {
    let Some((&[ie_type, l0, l1, octet4], rest)) = octets.split_first_chunk::<4>() else {
        return Err(IeFault::HeaderCut {
            octets: octets.len(),
        });
    };
    let length = u16::from_be_bytes([l0, l1]);
    let Some((content, rest)) = rest.split_at_checked(length.into()) else {
        return Err(IeFault::Length {
            key: (u16::from(ie_type), octet4 & 0x0f),
            length,
            available: rest.len(),
        });
    };
    *octets = rest;
    Ok(((u16::from(ie_type), octet4), content))
}

impl<'a> Iterator for Ies<'a> {
    type Item = Result<IeSlice<'a>, IeFault>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let ((ie_type, octet4), value) = match next_ie(&mut self.rest) {
            Ok(ie) => ie,
            Err(fault) => {
                self.rest = &[];
                return Some(Err(fault));
            }
        };
        Some(Ok(IeSlice {
            ie_type,
            length: value.len() as u16,
            instance: octet4 & 0x0f,
            spare: octet4 >> 4,
            value,
        }))
    }
}
