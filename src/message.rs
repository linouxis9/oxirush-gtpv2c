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

//! A GTPv2-C message, and the datagram that carries one or more of them (§5.5.1).

use alloc::vec::Vec;

use crate::Error;
use crate::check::{Context, Deviation, DeviationKind};
use crate::enums::CauseValue;
use crate::header::Header;
use crate::macros::gtpv2c_messages;
use crate::registry::*;
use oxirush_utils::fields::{Borrowing, Copying, MakeOctets};

/// The responses that a Cause alone can answer with.
macro_rules! rejections {
    ($($(#[$more:meta])* $number:literal $response:ident;)*) => {$(
        impl $response<'_> {
            /// Creates a response that rejects the request. It has only the Cause.
            $(#[$more])*
            pub fn rejected(cause: impl Into<crate::Cause>) -> Self {
                Self { cause: Some(cause.into()), ..Self::default() }
            }
        }
    )*
        #[cfg(feature = "node")]
        impl Body<'static> {
            /// The response of type `message_type` that has only the Cause.
            pub(crate) fn rejected(message_type: u8, cause: crate::Cause) -> Option<Self> {
                Some(match message_type {
                    $($number => $response::rejected(cause).into(),)*
                    _ => return None,
                })
            }
        }
    };
}

include!("message_types.rs");

/// Writes the name of the message, its TEID and its sequence number.
///
/// # Examples
///
/// ```
/// # use oxirush_gtpv2c::*;
/// let echo = Message {
///     header: Header::path(7),
///     body: EchoRequest::new(Recovery::new(1)).into(),
/// };
/// assert_eq!(echo.to_string(), "Echo Request (sequence 7)");
/// ```
impl core::fmt::Display for Message<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self.body.name() {
            Some(name) => f.write_str(name)?,
            None => write!(f, "GTPv2-C message type {}", self.body.message_type())?,
        }
        match self.header.teid {
            Some(teid) => write!(f, " (TEID {teid:#x}, sequence {})", self.header.sequence),
            None => write!(f, " (sequence {})", self.header.sequence),
        }
    }
}

/// Whether the header of a message type has no TEID (§5.4).
pub(crate) fn is_path(message_type: u8) -> bool {
    matches!(message_type, 1..=3)
}

/// A GTPv2-C message.
///
/// A decoded message borrows its octet values from the buffer.
/// [`into_owned`](Message::into_owned) copies them. `Debug` prints no key and no password.
#[derive(Clone, PartialEq, Eq)]
pub struct Message<'a> {
    /// The header.
    pub header: Header,
    /// The message type and the IEs.
    pub body: Body<'a>,
}

impl core::fmt::Debug for Message<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut debug = f.debug_struct("Message");
        debug.field("header", &self.header);
        match &self.body {
            // An unknown message can have keys, as an SRVCC request of TS 29.280 has
            Body::Other {
                message_type,
                octets,
            } => debug.field(
                "body",
                &format_args!("Other({message_type}, {} octets)", octets.len()),
            ),
            body => debug.field("body", body),
        };
        debug.finish()
    }
}

impl oxirush_utils::fields::IntoOwned for Message<'_> {
    type Owned = Message<'static>;
    fn into_owned(self) -> Message<'static> {
        Message {
            header: self.header,
            body: self.body.into_owned(),
        }
    }
}

/// A [`Message`] that owns its octets, for a struct that keeps it.
///
/// # Examples
///
/// ```
/// fn kept<T: Send + 'static>() {}
/// kept::<oxirush_gtpv2c::OwnedMessage>();
/// ```
pub type OwnedMessage = Message<'static>;

impl Message<'static> {
    /// Decodes one message and copies its octets, so that it does not borrow the buffer.
    ///
    /// Use it for a message that you keep. It is faster than [`decode`](Message::decode)
    /// followed by [`into_owned`](Message::into_owned).
    ///
    /// # Errors
    ///
    /// The same as for [`decode`](Message::decode).
    ///
    /// # Examples
    ///
    /// ```
    /// use oxirush_gtpv2c::*;
    ///
    /// let octets = Message::path(1, EchoRequest::new(Recovery::new(7))).encode()?;
    /// let kept: OwnedMessage = OwnedMessage::decode_owned(&octets)?;
    /// drop(octets);
    /// assert_eq!(kept.recovery(), Some(7));
    /// # Ok::<(), oxirush_gtpv2c::Error>(())
    /// ```
    pub fn decode_owned(octets: &[u8]) -> Result<Self, Error> {
        Self::decode_with::<Copying>(octets, None)
    }

    /// Decodes the request that follows a response of type `carrier` in a datagram, or any
    /// other message with `None`.
    #[cfg(feature = "node")]
    pub(crate) fn decode_after(octets: &[u8], carrier: Option<u8>) -> Result<Self, Error> {
        Self::decode_with::<Copying>(octets, carrier)
    }
}

impl<'a> Message<'a> {
    /// Creates a message without a TEID: an Echo Request, an Echo Response or a Version Not
    /// Supported Indication.
    pub fn path(sequence: u32, body: impl Into<Body<'a>>) -> Self {
        Self {
            header: Header::path(sequence),
            body: body.into(),
        }
    }

    /// Creates a message for the TEID of the peer.
    ///
    /// Use a TEID of 0 for a first request, when you do not know the TEID of the peer yet.
    pub fn tunnel(teid: u32, sequence: u32, body: impl Into<Body<'a>>) -> Self {
        Self {
            header: Header::tunnel(teid, sequence),
            body: body.into(),
        }
    }

    /// Copies the borrowed octets and returns an [`OwnedMessage`].
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> OwnedMessage {
        oxirush_utils::fields::IntoOwned::into_owned(self)
    }

    /// Returns the Cause of the message, if it has one.
    pub fn cause(&self) -> Option<CauseValue> {
        self.body.cause()
    }

    /// Returns the Restart Counter of the message, if it has a Recovery.
    pub fn recovery(&self) -> Option<u8> {
        self.body.recovery()
    }

    /// Decodes one message.
    ///
    /// `octets` must be exactly one message. For a datagram that can have several, use
    /// [`decode_datagram`](Self::decode_datagram).
    ///
    /// An IE that is unknown, repeated, or does not decode is not an error: it is kept as
    /// octets, and [`check`](Self::check) reports it. A message of another version of GTP is
    /// not an error either: look at `header.version`, or call [`check`](Self::check).
    ///
    /// # Errors
    ///
    /// - [`Error::TooShort`]: there are fewer octets than a header.
    /// - [`Error::MessageLength`]: the Message Length is not the length of the octets.
    /// - [`Error::Ies`]: an IE is longer than the rest of the message.
    ///
    /// The last two contain the header, and [`Error::answer`] is the Cause, so that you can
    /// answer the message.
    pub fn decode(octets: &'a [u8]) -> Result<Self, Error> {
        Self::decode_with::<Borrowing>(octets, None)
    }

    fn decode_with<'i, M: MakeOctets<'i, 'a>>(
        octets: &'i [u8],
        carrier: Option<u8>,
    ) -> Result<Self, Error> {
        let (header, message_type, length) = Header::decode(octets).ok_or(Error::TooShort {
            octets: octets.len(),
        })?;
        // Check the whole message before reading any IE (§7.7.1).
        let available = octets.len() - 4;
        if usize::from(length) != available {
            return Err(Error::MessageLength {
                header,
                message_type,
                length,
                available,
                carrier,
            });
        }
        let content = &octets[header.encoded_len()..];
        let body = Body::decode::<M>(message_type, content).map_err(|fault| Error::Ies {
            header,
            message_type,
            fault,
        })?;
        Ok(Self { header, body })
    }

    /// Decodes the messages of a datagram in wire order.
    ///
    /// Process the response first (§7.7.0). Each message has its own result.
    /// A length mismatch in a piggybacked request gives Cause 105 through
    /// [`Error::answer`]. Use [`crate::framing::check_piggyback`] to check the pair.
    pub fn decode_datagram(mut octets: &'a [u8]) -> Vec<Result<Self, Error>> {
        let mut messages = Vec::with_capacity(1 + usize::from(has_p_flag(octets)));
        let mut carrier = None;
        while let Some((first, rest)) = split_message(octets) {
            messages.push(Self::decode_with::<Borrowing>(first, carrier));
            carrier = (messages.len() == 1 && first[0] >> 5 == 2).then_some(first[1]);
            octets = rest;
        }
        messages.push(Self::decode_with::<Borrowing>(octets, carrier));
        messages
    }

    /// Encodes the message.
    ///
    /// It does not check the message: call [`check`](Self::check) first. It also encodes a
    /// message that breaks the specification, for tests: missing and unexpected IEs, spare
    /// bits, reserved values and a false Length are written as they are.
    ///
    /// # Errors
    ///
    /// Returns an error if a value cannot be written so that it decodes back to the same
    /// value: [`Error::Inconsistent`], [`Error::FieldLength`], [`Error::HeaderField`],
    /// [`Error::TooLong`] or [`Error::MessageTooLong`].
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        self.encode_into(&mut out)?;
        Ok(out)
    }

    /// Appends the encoded message to `out`.
    ///
    /// If there is an error, `out` does not change.
    ///
    /// # Errors
    ///
    /// The same as for [`encode`](Self::encode).
    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        self.encode_with(self.header.piggybacked, out)
    }

    /// Appends several messages to `out`, as one datagram.
    ///
    /// Sets the P flag on all messages except the last and clears it on the last.
    /// Use [`encode_into`](Self::encode_into) on each message to preserve explicit P flags.
    ///
    /// Call [`crate::framing::check_piggyback`] on the result to check the pair (§5.5.1).
    ///
    /// # Errors
    ///
    /// The same as for [`encode`](Self::encode).
    pub fn encode_datagram(messages: &[Message<'_>], out: &mut Vec<u8>) -> Result<(), Error> {
        let start = out.len();
        for (at, message) in messages.iter().enumerate() {
            if let Err(error) = message.encode_with(at + 1 < messages.len(), out) {
                out.truncate(start);
                return Err(error);
            }
        }
        Ok(())
    }

    fn encode_with(&self, piggybacked: bool, out: &mut Vec<u8>) -> Result<(), Error> {
        let start = out.len();
        let header = self.header.encoded_len();
        // A buffer with room is one that the caller uses again: it grows if it must.
        if out.capacity() == start {
            out.reserve(header + self.body.encoded_len());
        }
        out.resize(start + header, 0);
        let written = self.body.encode(out).and_then(|()| {
            let body = out.len() - start - header;
            debug_assert_eq!(
                body,
                self.body.encoded_len(),
                "the encoded length of the IEs is the one that is computed"
            );
            self.header.encode_into(
                self.body.message_type(),
                body,
                piggybacked,
                &mut out[start..],
            )
        });
        if written.is_err() {
            out.truncate(start);
        }
        written
    }

    /// Checks the message against TS 29.274 V19.6.0, and returns what is wrong.
    ///
    /// The deviations that have a Cause come first, in the order in which a receiver handles
    /// them (§7.7.1). Answer the first one, with [`Deviation::answer`].
    ///
    /// It checks:
    ///
    /// - the header, with its Message Length;
    /// - the IEs of the message and of each grouped IE: missing, unexpected and repeated IEs,
    ///   their Length, and values that do not decode;
    /// - the IEs that a rejection can have;
    /// - the PDN Type of a Create Session Request against the PDN Address
    ///   Allocation and the sender interface;
    /// - the PDN, SGW and S1-AP Cause conditions that the sender F-TEID
    ///   and the PDN list identify in a Forward Relocation Request;
    /// - the SGW control and user-plane fields of a Context Response from an AMF;
    /// - the values: spare bits, and reserved and spare values.
    ///
    /// The F-TEID of the sender says what a Forward Relocation Request must have (Table 7.3.1-1):
    ///
    /// | Source | IEs checked |
    /// |--------|-------------|
    /// | MME on S10, N26 or S3 | EPS PDN Connections, SGW control F-TEID, SGW node name, S1-AP Cause |
    /// | SGSN on S3 | EPS PDN Connections, SGW control F-TEID, SGW node name |
    /// | SGSN on S16 with an EPS PDN Connection | SGW control F-TEID, SGW node name |
    /// | AMF on N26 | SGW control F-TEID with a zero address, S1-AP Cause |
    ///
    /// It does not check:
    ///
    /// - most conditions of the conditional IEs, such as the interface or the procedure;
    /// - the content of an IE that this crate keeps as octets;
    /// - the TEIDs, the sequence numbers and the procedures.
    ///
    /// So a message without deviations can still be wrong.
    pub fn check(&self) -> Vec<Deviation> {
        let mut found = Vec::new();
        let context = Context {
            request: self.is_answered(),
            ..Context::message()
        };
        let read = self.body.as_read(context, &mut found).map(|body| Self {
            header: self.header,
            body,
        });
        found.extend(read.as_ref().unwrap_or(self).check_read());
        found.iter_mut().for_each(Deviation::set_filter_cause);
        found.sort_by_key(Deviation::priority);
        found
    }

    /// Whether the receiver answers the message with a Cause if it is wrong. It discards a
    /// message of another version (§7.7.2).
    fn is_answered(&self) -> bool {
        self.header.version == 2 && answered(self.body.message_type())
    }

    fn check_read(&self) -> Vec<Deviation> {
        let message_type = self.body.message_type();
        // An initial message can have such a Cause and rejects nothing (Table 8.4-1). The
        // rules for the IEs of a rejection are not for a Failure Indication (§6.1.1).
        let failure = matches!(message_type, 65 | 67 | 69) || is_initial(message_type);
        let rejection = self
            .body
            .cause()
            .filter(|cause| cause.rejects() && !failure);
        let context = Context {
            request: self.is_answered(),
            rejected: rejection,
            ..Context::message()
        };
        let mut found = self.header_deviations(context);
        crate::mm_context::check_message(&self.body, context, &mut found);
        if let Body::CreateSessionRequest(request) = &self.body {
            crate::check::pdn_type(request, &mut found);
        }
        crate::check::sgw_addresses(&self.body, context, &mut found);
        // The one rejection that needs another IE than the Cause (§6.1.1)
        if let Body::UeRegistrationQueryResponse(response) = &self.body
            && rejection.is_some()
            && response.imsi.is_none()
            && !response
                .raw
                .iter()
                .any(|ie| (ie.ie_type, ie.instance) == (1, 0))
        {
            let missing = DeviationKind::MandatoryMissing { ie: (1, 0) };
            found.push(Deviation::new("/gtpv2c/IMSI", "6.1.1", missing));
        }
        self.body.check_read(context, &mut found);
        found
    }

    /// The deviations of the header (§5.5.1).
    fn header_deviations(&self, context: Context) -> Vec<Deviation> {
        use DeviationKind::Rule;
        let header = &self.header;
        let message_type = self.body.message_type();
        let known = !matches!(self.body, Body::Other { .. });
        let path = known && is_path(message_type);
        let tunnel = known && !path;
        let wide = header.overflow().map(|(field, _)| match field {
            "Version" => ("/header/Version", "version too large: expected at most 7"),
            "Spare" => ("/header/Spare", "spare bits of octet 1 are too large"),
            "Sequence Number" => (
                "/header/Sequence Number",
                "sequence number too large: expected at most 16777215",
            ),
            "Message Priority" => (
                "/header/Message Priority",
                "message priority too large: expected at most 15",
            ),
            _ => (
                "/header/Spare octet",
                "spare bits of the last octet are too large",
            ),
        });
        let (wide_field, too_wide) = wide.unwrap_or_default();
        #[rustfmt::skip]
        let rules = [
            (header.version != 2, "/header/Version", "7.7.2", DeviationKind::Version { found: header.version }),
            (wide.is_some(), wide_field, "5.5.1", Rule(too_wide)),
            (header.spare != 0, "/header/Spare", "5.5.1", DeviationKind::SpareBits),
            (header.spare_last != 0, "/header/Spare octet", "5.5.1", DeviationKind::SpareBits),
            (path && header.teid.is_some(), "/header/TEID", "5.5.1", Rule("unexpected TEID: an Echo message or a Version Not Supported Indication has none")),
            (tunnel && header.teid.is_none(), "/header/TEID", "5.5.1", Rule("missing TEID")),
            (header.priority.is_some() && header.teid.is_none(), "/header/Message Priority", "5.5.1", Rule("unexpected message priority: a header without a TEID has none")),
            (known && header.piggybacked && request_after(message_type).is_none(), "/header/P", "5.5.1", Rule("unexpected P flag: only a Create Session Response and a Create Bearer Response can have it")),
        ];
        let broken = rules.into_iter().filter(|(broken, ..)| *broken);
        let mut found: Vec<Deviation> = broken
            .map(|(_, path, clause, kind)| Deviation::new(path, clause, kind))
            .collect();
        // The Message Length counts the octets after the first four (§7.7.3).
        if let Some(length) = header.length
            && usize::from(length) != header.encoded_len() - 4 + self.body.encoded_len()
        {
            let rule = Rule("wrong Message Length");
            let mut deviation = Deviation::new("/header/Message Length", "7.7.3", rule);
            deviation.cause = context.invalid_length();
            found.push(deviation);
        }
        found
    }
}

/// Whether the receiver answers a wrong message of this type with a Cause.
pub(crate) fn answered(message_type: u8) -> bool {
    // An Echo Response has no Cause (§7.1.2)
    message_type != 1 && is_initial(message_type) && has_reply(message_type)
}

/// The only request that can follow this response (§5.5.1).
pub(crate) fn request_after(message_type: u8) -> Option<u8> {
    match message_type {
        33 => Some(95),
        96 => Some(34),
        _ => None,
    }
}

fn has_p_flag(octets: &[u8]) -> bool {
    octets.first().is_some_and(|octet| octet & 0x10 != 0)
}

/// Splits at the first message boundary if the P flag announces another message.
pub(crate) fn split_message(octets: &[u8]) -> Option<(&[u8], &[u8])> {
    if !has_p_flag(octets) {
        return None;
    }
    let (header, _, length) = Header::decode(octets)?;
    let end = 4 + usize::from(length);
    (header.encoded_len() <= end && end < octets.len()).then(|| octets.split_at(end))
}

#[cfg(feature = "tree")]
pub(crate) mod forms {
    use oxirush_utils::tree::{self, Members, Reading, Refused, Tree, Value};

    use super::{Body, Message};
    use crate::header::Header;

    /// The members that the tree of a message may have.
    pub(crate) const NAMES: &[&str] = &["message", "header", "ies"];

    /// The members that the header of the tree of a message may have. A Message Length is
    /// written in place of the true one.
    pub(crate) const HEADER: &[&str] = &[
        "Version",
        "P",
        "Spare",
        "TEID",
        "Sequence Number",
        "Message Priority",
        "Spare octet",
        "Message Length",
    ];

    /// `{"message": NAME, "header": {"TEID": ..., "Sequence Number": ...}, "ies": {...}}`,
    /// with the other fields of the header where they are not what a sender writes.
    impl Tree for Message<'_> {
        const NAME: &'static str = "GTPv2-C message";

        fn to_tree(&self) -> Value {
            let mut members = Members::new();
            members.put(
                "message",
                match self.body.name() {
                    Some(name) => tree::text(name),
                    None => tree::unsigned(self.body.message_type().into()),
                },
            );
            members.put("header", header_tree(&self.header));
            members.put("ies", self.body.ies_tree());
            members.finish()
        }

        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            let read = reading.members(value, NAMES)?;
            let kind =
                reading.member(&read, "message", |value, reading| match value.is_number() {
                    true => {
                        let code = reading.unsigned(value, 0, 255)? as u8;
                        match crate::table::message_type_info(code) {
                            Some(info) => Err(reading.refuse(
                                tree::ErrorKind::Value,
                                alloc::format!(
                                    "expected the name \"{}\", found its number {code}",
                                    info.name()
                                ),
                            )),
                            None => Ok(Err(code)),
                        }
                    }
                    false => Ok(Ok(reading.named(value, &Body::names())?)),
                })?;
            let header = reading.member(&read, "header", read_header)?;
            let body = reading.member(&read, "ies", |value, reading| {
                Body::from_ies_tree(kind, value, reading)
            })?;
            Ok(Self { header, body })
        }
    }

    /// The tree of a header. Fields with their usual value are left out.
    fn header_tree(header: &Header) -> Value {
        let mut members = Members::new();
        if header.version != 2 {
            members.put("Version", tree::unsigned(header.version.into()));
        }
        if header.piggybacked {
            members.put("P", Value::Bool(true));
        }
        if header.spare != 0 {
            members.put("Spare", tree::unsigned(header.spare.into()));
        }
        members.put_optional("TEID", header.teid.map(|teid| tree::unsigned(teid.into())));
        members.put("Sequence Number", tree::unsigned(header.sequence.into()));
        members.put_optional(
            "Message Priority",
            header
                .priority
                .map(|priority| tree::unsigned(priority.into())),
        );
        if header.spare_last != 0 {
            members.put("Spare octet", tree::unsigned(header.spare_last.into()));
        }
        members.put_optional(
            "Message Length",
            header.length.map(|length| tree::unsigned(length.into())),
        );
        members.finish()
    }

    /// The header that the tree of a header writes.
    fn read_header(value: &Value, reading: &mut Reading) -> Result<Header, Refused> {
        let read = reading.members(value, HEADER)?;
        let small = |reading: &mut Reading, name: &'static str, most: u64| {
            reading.optional(&read, name, |value, reading| {
                reading.unsigned(value, 0, most)
            })
        };
        let version = small(reading, "Version", 7)?.unwrap_or(2) as u8;
        let piggybacked = reading
            .optional(&read, "P", |value, reading| reading.boolean(value))?
            .unwrap_or(false);
        let teid = reading.optional(&read, "TEID", |value, reading| {
            reading.unsigned(value, 0, u32::MAX.into())
        })?;
        let spare = small(reading, "Spare", if teid.is_some() { 3 } else { 7 })?.unwrap_or(0) as u8;
        let sequence = reading.member(&read, "Sequence Number", |value, reading| {
            reading.unsigned(value, 0, 0xff_ffff)
        })? as u32;
        let priority = small(reading, "Message Priority", 15)?.map(|priority| priority as u8);
        let spare_last = small(
            reading,
            "Spare octet",
            if priority.is_some() { 15 } else { 255 },
        )?
        .unwrap_or(0) as u8;
        let length = small(reading, "Message Length", 65535)?.map(|length| length as u16);
        Ok(Header {
            version,
            piggybacked,
            teid: teid.map(|teid| teid as u32),
            sequence,
            priority,
            spare,
            spare_last,
            length,
        })
    }

    impl Message<'_> {
        /// Returns the message as a JSON tree.
        ///
        /// The tree has the keys and the passwords of the message in clear.
        pub fn to_tree(&self) -> Value {
            Tree::to_tree(self)
        }

        /// Creates a message from a JSON tree.
        ///
        /// # Errors
        ///
        /// Returns an error with the path of the part of the tree that is wrong.
        pub fn from_tree(value: &Value) -> Result<crate::OwnedMessage, tree::Error> {
            tree::from_value(value).map_err(|error| crate::paths::located(value, error))
        }
    }
}
