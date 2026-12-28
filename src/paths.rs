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

//! Reads and edits the JSON tree of a message by path.
//!
//! A path starts with `/gtpv2c` for the IEs or `/header` for the header, for example
//! `/gtpv2c/Bearer Contexts to be created/0/EPS Bearer ID`. The names are those of the
//! tables of TS 29.274. Write a `/` in a name as `~1`.
//!
//! Pass text directly or parse a [`tree::Path`] once to reuse it across messages.
//!
//! An IE that appears more than once is a list. An IE that the crate keeps as octets is
//! `{"octets": "...", "Instance": 0}`. Its name is the one of its type. It is the number if
//! the type is unknown, or if an IE of another type has this name in the table.
//!
//! An IE with spare bits in its header is an object with `"Header Spare"` beside its IEs or
//! its fields. A value with spare bits of its own has `"Spare"`, such as
//! `{"value": 5, "Spare": 1}` instead of `5`. A path can name these members in both cases.
//!
//! The IEs of a tree are in the order of the message. If a message has IEs of one list in
//! different places, the tree puts them together, and the message changes when you encode
//! it again.

use alloc::vec::Vec;

use oxirush_utils::tables::SpareMember;
use oxirush_utils::tree::{self, Members, Reading, Refused, Takes, Value};

use crate::Gtpv2c;
use crate::ie::RawIe;
use crate::table::{IeTypeInfo, Row};

/// The tree of an IE that is kept as octets.
fn raw_tree(ie: &RawIe) -> Value {
    let mut members = Members::new();
    members.put("octets", tree::octets(&ie.octets));
    members.put("Instance", tree::unsigned(ie.instance.into()));
    if ie.spare != 0 {
        members.put("Spare", tree::unsigned(ie.spare.into()));
    }
    members.put_optional(
        "length",
        ie.length.map(|length| tree::unsigned(length.into())),
    );
    members.finish()
}

fn read_raw<'a>(
    (ie_type, row_instance): (u16, u8),
    value: &Value,
    reading: &mut Reading,
) -> Result<RawIe<'a>, Refused> {
    let read = reading.members(value, &["octets", "Instance", "Spare", "length"])?;
    let octets = reading.member(&read, "octets", |value, reading| reading.octets(value))?;
    let instance = reading.optional(&read, "Instance", |value, reading| {
        reading.unsigned(value, 0, 15)
    })?;
    let spare = reading.optional(&read, "Spare", |value, reading| {
        reading.unsigned(value, 0, 15)
    })?;
    let length = reading.optional(&read, "length", |value, reading| {
        reading.unsigned(value, 0, 65535)
    })?;
    Ok(RawIe {
        ie_type,
        instance: instance.map_or(row_instance, |instance| instance as u8),
        spare: spare.unwrap_or(0) as u8,
        length: length.map(|length| length as u16),
        octets: octets.into(),
    })
}

/// The members of the tree of an IE that is kept as octets.
const KEPT: Takes = Takes::Members(
    None,
    &[
        ("octets", &Takes::Octets(None)),
        ("Instance", &Takes::Number(15)),
        ("Spare", &Takes::Number(15)),
        ("length", &Takes::Number(u16::MAX as u64)),
    ],
);

impl oxirush_utils::tables::TreeProtocol for Gtpv2c {
    const MESSAGE_MEMBERS: &'static [&'static str] = crate::message::forms::NAMES;
    const HEADER_MEMBERS: &'static [&'static str] = crate::message::forms::HEADER;
    const KEPT: &'static Takes = &KEPT;
    // Senders do not all use the order of the tables. A tree keeps the order of the message.
    const WIRE_ORDER: bool = true;
    const SPARE: Option<SpareMember<Self>> = Some(SpareMember {
        name: "Header Spare",
        max: 15,
        bits: |(_, octet)| (octet >> 4).into(),
        with: |(ie_type, octet), bits| (ie_type, octet | (bits as u8) << 4),
    });

    fn raw_tree(ie: &RawIe) -> Value {
        raw_tree(ie)
    }

    fn read_raw<'a>(
        key: (u16, u8),
        value: &Value,
        reading: &mut Reading,
    ) -> Result<RawIe<'a>, Refused> {
        read_raw(key, value, reading)
    }
}

/// Gives the error of a tree a path that [`select`] accepts.
pub(crate) fn located(tree: &Value, error: tree::Error) -> tree::Error {
    oxirush_utils::tables::located::<Gtpv2c>(tree, error)
}

/// Returns the values at `path` in the tree of a message.
///
/// The result is empty if the message does not have the IE.
///
/// # Errors
///
/// [`ErrorKind`](tree::ErrorKind) has all kinds. The usual ones are:
///
/// - `NoSuchMember`: the path has a name that this part of the message cannot have. A wrong
///   name below an IE that is missing is not an error.
/// - `Path`: the path does not start with `/gtpv2c` or `/header`.
///
/// # Examples
///
/// Parse a path once and use it to read and edit the same IE.
///
/// ```
/// use oxirush_gtpv2c::{EchoRequest, Message, paths, tree};
///
/// let mut message = Message::path(1, EchoRequest::new(5)).to_tree();
/// let recovery = tree::Path::new("/gtpv2c/Recovery")?;
/// assert_eq!(paths::select(&message, &recovery)?, [&tree!(5)]);
/// paths::set(&mut message, &recovery, 6)?;
/// assert_eq!(paths::select(&message, &recovery)?, [&tree!(6)]);
/// # Ok::<(), tree::Error>(())
/// ```
pub fn select<'v>(
    tree: &'v Value,
    path: &(impl tree::AsPath + ?Sized),
) -> Result<Vec<&'v Value>, tree::Error> {
    oxirush_utils::tables::select::<Gtpv2c>(tree, path)
}

/// Returns the table row and the IE type of the IE at `path`.
///
/// The message can lack the IE. The result is `None` if the path is not that of an IE in
/// a table, for example in the header or inside a value.
///
/// # Errors
///
/// The same as for [`select`].
///
/// # Examples
///
/// ```
/// use oxirush_gtpv2c::{paths, tree};
///
/// let tree = tree!({"message": "Echo Request", "header": {"Sequence Number": 1}, "ies": {"Recovery": 7}});
/// let row = paths::row_at(&tree, "/gtpv2c/Sending Node Features")?;
/// assert!(row.is_some_and(|(row, info)| (row.name, info.ie_type) == ("Sending Node Features", 152)));
/// assert!(paths::row_at(&tree, "/header/Sequence Number")?.is_none());
/// # Ok::<(), tree::Error>(())
/// ```
pub fn row_at(
    tree: &Value,
    path: &(impl tree::AsPath + ?Sized),
) -> Result<Option<(&'static Row, &'static IeTypeInfo)>, tree::Error> {
    oxirush_utils::tables::row_at::<Gtpv2c>(tree, path)
}

/// Sets the value at `path` in the tree of a message.
///
/// It adds the IE if the message does not have it, with the grouped IEs around it. To add
/// an entry to a list, use its length as the position.
///
/// It does not check the value. [`Message::from_tree`](crate::Message::from_tree) does.
///
/// # Errors
///
/// The tree does not change if there is an error. [`ErrorKind`](tree::ErrorKind) has all
/// kinds. The usual ones are:
///
/// - `NoSuchMember`: the path has a name that this part of the message cannot have.
/// - `NothingSelected`: the path is inside a value that the message does not have. Set
///   the whole value instead.
pub fn set(
    tree: &mut Value,
    path: &(impl tree::AsPath + ?Sized),
    value: impl Into<Value>,
) -> Result<(), tree::Error> {
    oxirush_utils::tables::set::<Gtpv2c>(tree, path, value)
}

/// Removes the value at `path` from the tree of a message.
///
/// `path` can be an IE, all the IEs of a list, one entry of a list, or a member of a value.
///
/// # Errors
///
/// The tree does not change if there is an error. [`ErrorKind`](tree::ErrorKind) has all
/// kinds. The usual ones are:
///
/// - `NoSuchMember`: the path has a name that this part of the message cannot have.
/// - `NothingSelected`: the message has no value at `path`.
///
/// # Examples
///
/// ```
/// use oxirush_gtpv2c::{paths, tree};
///
/// let mut tree = tree!({"message": "Echo Request", "header": {"Sequence Number": 1}, "ies": {"Recovery": 7}});
/// paths::remove(&mut tree, "/gtpv2c/Recovery")?;
/// assert!(paths::select(&tree, "/gtpv2c/Recovery")?.is_empty());
/// # Ok::<(), tree::Error>(())
/// ```
pub fn remove(tree: &mut Value, path: &(impl tree::AsPath + ?Sized)) -> Result<(), tree::Error> {
    oxirush_utils::tables::remove::<Gtpv2c>(tree, path)
}
