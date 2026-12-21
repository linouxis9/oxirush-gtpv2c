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

//! What `check()` finds: [`Deviation`] and its kinds, and the rules of GTPv2-C.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::enums::CauseValue;
use crate::ie::{Codec, IeType, RawIe};
use crate::registry::ie_type_info;
use crate::table::{Interfaces, Presence, Row, Table};
use oxirush_utils::tables::{Raw as _, TableFinding};

pub(crate) use oxirush_utils::fields::Path;

/// A way in which a message breaks TS 29.274.
///
/// [`Message::check`](crate::Message::check) returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deviation {
    /// The path of the wrong part in the tree of the message.
    ///
    /// For example, `/gtpv2c/Bearer Contexts to be created/0/EPS Bearer ID` is an IE, and
    /// `/header/TEID` is a field of the header. `paths::select` accepts it. A `/` in a name
    /// is written `~1`.
    pub path: String,
    /// The clause or the table of TS 29.274 that the message breaks.
    pub clause: &'static str,
    /// What is wrong.
    pub kind: DeviationKind,
    /// The Cause that the receiver answers with, if the message is a request that it must
    /// reject. `None` if the receiver ignores the problem, and in a response.
    pub cause: Option<CauseValue>,
    /// The IE type and instance of the IE at `path`, when the deviation is in its value.
    pub(crate) ie: Option<(u16, u8)>,
}

/// What is wrong with a message.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeviationKind {
    /// A mandatory IE is missing.
    MandatoryMissing {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// The value of a mandatory IE does not decode.
    MandatoryIncorrect {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// A conditional IE is missing, and the message shows that it is required.
    ConditionalMissing {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// A required IE has a length of 0.
    NullLength {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// The value of a conditional IE does not decode.
    ConditionalIncorrect {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// The value of an optional or conditional-optional IE does not decode. The receiver
    /// ignores the IE.
    Incorrect {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// An IE appears more often than its table allows. The receiver uses the first one.
    Repeated {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// An IE has a type or an instance that is not in the table of the message. The receiver
    /// discards it.
    Unexpected {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// An IE is present, and another IE of the message says that it must not be.
    Excluded {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// A response that rejects the request has an IE that is not allowed there (§6.1.1).
    WithRejection {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// The Length of an IE is not the length of its content.
    InvalidLength {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// An IE is shorter than its fixed length.
    FixedLength {
        /// The IE type and the instance.
        ie: (u16, u8),
        /// The length of the IE, in octets.
        length: usize,
    },
    /// The IE type is not in Table 8.1-1. The receiver discards the IE.
    UnknownType {
        /// The IE type and the instance.
        ie: (u16, u8),
    },
    /// The message type is not in Table 6.1-1. The receiver discards the message.
    UnknownMessage {
        /// The message type.
        message_type: u8,
    },
    /// Spare bits are not zero. The receiver ignores them.
    SpareBits,
    /// The value is spare or unknown. The receiver ignores it.
    SpareValue {
        /// The value.
        value: u32,
    },
    /// The value is reserved. The receiver treats the IE as incorrect.
    ReservedValue {
        /// The value.
        value: u32,
    },
    /// A sender must not use this value. The receiver reads it as another one.
    ReadAs {
        /// The value.
        value: u32,
        /// The value that the receiver reads.
        read: u32,
    },
    /// A field disagrees with the flags of its IE, or would decode as another value.
    Inconsistent {
        /// The field.
        field: &'static str,
    },
    /// Another rule, in words.
    Rule(&'static str),
}

impl Deviation {
    /// Creates a deviation that the receiver ignores.
    pub fn new(path: impl fmt::Display, clause: &'static str, kind: DeviationKind) -> Self {
        Self {
            path: format!("{path}"),
            clause,
            kind,
            cause: None,
            ie: None,
        }
    }

    /// Returns the type and the instance of the IE that is missing or wrong.
    ///
    /// A receiver puts them in the Cause of its answer, as the offending IE.
    pub fn offending_ie(&self) -> Option<(u16, u8)> {
        let ie = match self.kind {
            DeviationKind::MandatoryMissing { ie }
            | DeviationKind::MandatoryIncorrect { ie }
            | DeviationKind::ConditionalMissing { ie }
            | DeviationKind::ConditionalIncorrect { ie }
            | DeviationKind::InvalidLength { ie }
            | DeviationKind::FixedLength { ie, .. } => Some(ie),
            _ => self.ie,
        };
        self.cause.and(ie)
    }
}

impl fmt::Display for Deviation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = |(ie_type, instance): (u16, u8)| match ie_type_info(ie_type) {
            Some(info) if instance == 0 => alloc::string::ToString::to_string(info.name),
            Some(info) => format!("{} of instance {instance}", info.name),
            None => format!("IE type {ie_type}"),
        };
        match &self.kind {
            DeviationKind::MandatoryMissing { ie } => {
                write!(f, "the mandatory {} is missing", name(*ie))
            }
            DeviationKind::MandatoryIncorrect { ie } => {
                write!(f, "the mandatory {} does not decode", name(*ie))
            }
            DeviationKind::ConditionalMissing { ie } => {
                write!(f, "{} is missing where its condition holds", name(*ie))
            }
            DeviationKind::ConditionalIncorrect { ie } => {
                write!(f, "the conditional {} does not decode", name(*ie))
            }
            DeviationKind::NullLength { ie } => {
                write!(
                    f,
                    "{} has a null length where it needs its value",
                    name(*ie)
                )
            }
            DeviationKind::Incorrect { ie } => {
                write!(f, "{} does not decode, and is taken as absent", name(*ie))
            }
            DeviationKind::Repeated { ie } => {
                write!(
                    f,
                    "{} is present more times than its table allows",
                    name(*ie)
                )
            }
            DeviationKind::Unexpected { ie } => write!(f, "{} is no IE of this table", name(*ie)),
            DeviationKind::Excluded { ie } => {
                write!(f, "{} is present but its condition is not met", name(*ie))
            }
            DeviationKind::WithRejection { ie } => {
                write!(f, "{} accompanies a rejection", name(*ie))
            }
            DeviationKind::InvalidLength { ie } => write!(
                f,
                "{} has a Length that is not the length of its content",
                name(*ie)
            ),
            DeviationKind::FixedLength { ie, length } => {
                write!(
                    f,
                    "{} has {length} octets, fewer than its fixed length",
                    name(*ie)
                )
            }
            DeviationKind::UnknownType { ie } => {
                write!(f, "IE type {} is in no table of Release 19", ie.0)
            }
            DeviationKind::UnknownMessage { message_type } => {
                write!(
                    f,
                    "message type {message_type} is in no table of Release 19"
                )
            }
            DeviationKind::SpareBits => write!(f, "spare bits are not zero"),
            DeviationKind::SpareValue { value } => write!(f, "{value} is a spare value"),
            DeviationKind::ReservedValue { value } => write!(f, "{value} is a reserved value"),
            DeviationKind::ReadAs { value, read } => {
                write!(f, "{value} is no value to send, and is read as {read}")
            }
            DeviationKind::Inconsistent { field } => {
                write!(
                    f,
                    "{field} disagrees with the flags or the other fields of its IE"
                )
            }
            DeviationKind::Rule(rule) => write!(f, "{rule}"),
        }?;
        write!(f, " (TS 29.274 {}), at {}", self.clause, self.path)?;
        if let Some(cause) = self.cause {
            write!(f, ": the answer is \"{cause}\"")?;
        }
        Ok(())
    }
}

/// What the check of an IE depends on: the presence of the grouped IEs around it, and
/// whether the message is a request or a rejection. Public only for a trait of
/// oxirush-utils.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub struct Context {
    pub(crate) view: Presence,
    /// In a request that the receiver answers with a Cause.
    pub(crate) request: bool,
    /// The Cause of a response that rejects the request, at the message level.
    pub(crate) rejected: Option<CauseValue>,
}

impl Context {
    /// The message level of a message, which no receiver answers.
    pub(crate) fn message() -> Self {
        Self {
            view: Presence::Mandatory,
            request: false,
            rejected: None,
        }
    }

    /// The context of the IEs of a grouped IE of the row of presence `presence` (§6.1.1).
    pub(crate) fn within(self, presence: Presence) -> Self {
        let view = match (self.view, presence) {
            (Presence::Optional, _) | (_, Presence::Optional) => Presence::Optional,
            (Presence::ConditionalOptional, _) | (_, Presence::ConditionalOptional) => {
                Presence::ConditionalOptional
            }
            (Presence::Mandatory, Presence::Mandatory) => Presence::Mandatory,
            _ => Presence::Conditional,
        };
        Self {
            view,
            rejected: None,
            ..self
        }
    }

    /// The Cause of an answer to a mandatory IE of the scope that is missing, or that is
    /// there and incorrect (§7.7.6, §7.7.8).
    pub(crate) fn cause(self, missing: bool) -> Option<CauseValue> {
        match (self.request, self.view, missing) {
            (false, ..) | (_, Presence::Optional | Presence::ConditionalOptional, _) => None,
            (true, Presence::Mandatory, true) => Some(CauseValue::MandatoryIeMissing),
            (true, Presence::Conditional, true) => Some(CauseValue::ConditionalIeMissing),
            (true, _, false) => Some(CauseValue::MandatoryIeIncorrect),
        }
    }

    /// The Cause of an answer to a request of an IE whose Length is not the length of its
    /// content (§7.7.7).
    pub(crate) fn invalid_length(self) -> Option<CauseValue> {
        self.request.then_some(CauseValue::InvalidLength)
    }

    /// The Cause of an answer to a conditional IE of the scope that is missing where its
    /// condition holds (§7.7.6).
    pub(crate) fn conditional_cause(self) -> Option<CauseValue> {
        match (self.request, self.view) {
            (true, Presence::Mandatory | Presence::Conditional) => {
                Some(CauseValue::ConditionalIeMissing)
            }
            _ => None,
        }
    }
}

/// A finding of a field of oxirush-utils, as a deviation that the receiver ignores: spare
/// bits by §8.2.1.
impl oxirush_utils::fields::Deviate for Deviation {
    fn found(
        path: &Path<'_>,
        clause: Option<&'static str>,
        finding: oxirush_utils::fields::Finding,
    ) -> Self {
        use oxirush_utils::fields::Finding;
        let kind = match finding {
            Finding::SpareBits => DeviationKind::SpareBits,
            Finding::SpareValue { value } => DeviationKind::SpareValue { value },
            Finding::ReservedValue { value } => DeviationKind::ReservedValue { value },
            Finding::ReadAs { value, read } => DeviationKind::ReadAs { value, read },
            Finding::Inconsistent { field } => DeviationKind::Inconsistent { field },
            Finding::Rule(rule) => DeviationKind::Rule(rule),
        };
        Deviation::new(path, clause.unwrap_or("8.2.1"), kind)
    }
}

/// The deviations of the value of an IE, without those of the IEs in a grouped IE. An
/// invalid value gets the Cause of a mandatory or conditional IE (§7.7.8). Spare values
/// and spare bits get none.
#[cold]
#[inline(never)]
fn value_deviations(
    found: &mut [Deviation],
    path: &Path<'_>,
    grouped: bool,
    key: (u16, u8),
    presence: Presence,
    context: Context,
) {
    let here = format!("{path}");
    let own = |at: &str| {
        let below = at.strip_prefix(&here[..]);
        below.is_some_and(|below| below.is_empty() || !grouped && below.starts_with('/'))
    };
    for deviation in found.iter_mut().filter(|deviation| own(&deviation.path)) {
        deviation.ie = Some(key);
        let invalid = matches!(
            deviation.kind,
            DeviationKind::ReservedValue { .. }
                | DeviationKind::FixedLength { .. }
                | DeviationKind::Inconsistent { .. }
                | DeviationKind::Rule(_)
        );
        if invalid && matches!(presence, Presence::Mandatory | Presence::Conditional) {
            deviation.cause = context.cause(false);
        }
    }
}

/// The IE types that every rejection can have beside the Cause (§6.1.1): PCO, Recovery,
/// ULI, Load and Overload Control Information, Bearer Context and LDN.
const WITH_REJECTION: [u16; 7] = [78, 3, 86, 181, 180, 93, 151];

/// The other IE types that one kind of rejection can have (§6.1.1), by the table of its
/// message.
const WITH_TABLE: [(&str, u16); 11] = [
    ("7.3.2-1", 119),
    ("7.2.11.2-1", 154),
    ("7.2.11.2-1", 1),
    ("7.2.2-1", 156),
    ("7.3.15-1", 1),
    ("7.3.15-1", 75),
    ("7.3.6-1", 1),
    ("7.3.22-1", 1),
    ("7.2.4-1", 172),
    ("7.2.16-1", 172),
    ("7.2.10.2-1", 172),
];

/// Whether a response with a rejection Cause may have the IEs of a row.
fn with_rejection(table: &str, row: &Row) -> bool {
    let ie_type = row.ie_type.0;
    ie_type == 2
        || WITH_REJECTION.contains(&ie_type)
        || WITH_TABLE
            .iter()
            .any(|(id, of)| *id == table && *of == ie_type)
}

/// How many IEs of a row a message needs. In a rejection, only the Cause is mandatory
/// (§6.1.1).
#[inline]
fn mandatory(row: &Row, context: Context) -> usize {
    let needed = row
        .roles
        .iter()
        .filter(|role| role.presence == Presence::Mandatory)
        .count();
    match context.rejected {
        Some(_) => needed.min(usize::from(row.ie_type.0 == 2)),
        None => needed,
    }
}

/// The rules of clause 7.7 and §6.1.1, for the checks of oxirush-utils.
impl oxirush_utils::tables::Checking for crate::Gtpv2c {
    type Deviation = Deviation;
    type Context = Context;

    fn context(_interfaces: Interfaces) -> Context {
        Context::message()
    }

    #[inline]
    fn interfaces(_context: Context) -> Interfaces {
        Interfaces
    }

    fn deviation(
        path: &dyn fmt::Display,
        table: &'static Table,
        finding: TableFinding<(u16, u8)>,
        context: Context,
    ) -> Deviation {
        let (clause, kind, cause) = match finding {
            TableFinding::MandatoryMissing(ie) => (
                "7.7.6",
                DeviationKind::MandatoryMissing { ie },
                context.cause(true),
            ),
            TableFinding::MandatoryIncorrect(ie) => (
                "7.7.8",
                DeviationKind::MandatoryIncorrect { ie },
                context.cause(false),
            ),
            TableFinding::ConditionalIncorrect(ie) => (
                "7.7.8",
                DeviationKind::ConditionalIncorrect { ie },
                context.cause(false),
            ),
            TableFinding::Incorrect(ie) => ("7.7.8", DeviationKind::Incorrect { ie }, None),
            TableFinding::ConditionalMissing(ie) => (
                "7.7.6",
                DeviationKind::ConditionalMissing { ie },
                context.conditional_cause(),
            ),
            TableFinding::NullLength(ie) => (table.id, DeviationKind::NullLength { ie }, None),
            TableFinding::Repeated(ie) => ("7.7.10", DeviationKind::Repeated { ie }, None),
            TableFinding::Excluded(ie) => (table.id, DeviationKind::Excluded { ie }, None),
            TableFinding::Unexpected(ie) | TableFinding::NotOnInterface(ie) => {
                ("7.7.9", DeviationKind::Unexpected { ie }, None)
            }
            TableFinding::WithRejection(ie) => ("6.1.1", DeviationKind::WithRejection { ie }, None),
            TableFinding::InvalidLength(ie) => (
                "7.7.7",
                DeviationKind::InvalidLength { ie },
                context.invalid_length(),
            ),
        };
        let mut deviation = Deviation::new(path, clause, kind);
        deviation.cause = cause;
        deviation
    }

    #[inline]
    fn mandatory(row: &Row, context: Context) -> usize {
        mandatory(row, context)
    }

    #[inline]
    fn rejected(table: &'static str, row: &Row, _count: usize, context: Context) -> bool {
        context.rejected.is_some() && !with_rejection(table, row)
    }

    #[inline]
    fn within(context: Context, presence: Presence) -> Context {
        context.within(presence)
    }

    /// The deviation of a message type that Table 6.1-1 does not have (§7.7.4).
    fn unknown_message(message_type: u8) -> Option<Deviation> {
        let kind = DeviationKind::UnknownMessage { message_type };
        Some(Deviation::new("/message", "7.7.4", kind))
    }

    /// An IE that is shorter than its fixed length is an error. The octets after it belong
    /// to a later release (§7.7.7).
    #[inline]
    fn check_value_more<'a, T: Codec<'a, P = Self> + IeType>(
        value: &T,
        _table: &'static Table,
        row: &'static Row,
        path: &Path<'_>,
        context: Context,
        found: &mut Vec<Deviation>,
        from: usize,
    ) {
        let key = row.ie_type;
        let fixed = T::FIXED.or_else(|| ie_type_info(T::IE_TYPE).and_then(|info| info.fixed));
        if let Some(fixed) = fixed {
            let length = value.encoded_len();
            if length < usize::from(fixed) {
                let kind = DeviationKind::FixedLength { ie: key, length };
                found.push(Deviation::new(path, "7.7.7", kind));
            }
        }
        if found.len() > from {
            let grouped = T::TABLE.is_some();
            let presence = oxirush_utils::tables::presence(row, context);
            value_deviations(&mut found[from..], path, grouped, key, presence, context);
        }
    }

    /// An IE of length 0 whose type has a fixed length (§7.7.7). A mandatory IE already has
    /// a deviation for it.
    fn check_scope_more<'a, S: oxirush_utils::tables::Scope<'a, P = Self>>(
        scope: &S,
        path: &Path<'_>,
        _context: Context,
        found: &mut Vec<Deviation>,
        from: usize,
    ) {
        let raws = scope.raw();
        let short = |ie: &RawIe| {
            ie.is_null()
                && ie.has_true_length()
                && S::TABLE.row_of(ie.key()).is_some()
                && ie_type_info(ie.ie_type)
                    .and_then(|info| info.fixed)
                    .is_some_and(|fixed| fixed > 0)
        };
        if !raws.iter().any(short) {
            return;
        }
        let positions = oxirush_utils::tables::kept_positions(scope);
        for (at, ie) in raws.iter().enumerate().filter(|(_, ie)| short(ie)) {
            let key = ie.key();
            let told = found[from..]
                .iter()
                .any(|deviation| deviation.kind == DeviationKind::NullLength { ie: key });
            if !told {
                let here = oxirush_utils::tables::kept_path(scope, &positions, at, path);
                let kind = DeviationKind::FixedLength { ie: key, length: 0 };
                found.push(Deviation::new(&here, "7.7.7", kind));
            }
        }
    }

    fn unexpected(
        path: &str,
        table: &'static Table,
        ie: &RawIe,
        _context: Context,
    ) -> Option<Deviation> {
        // The instance, bits 4 to 1 of octet 4: the receiver ignores the spare bits 8 to 5
        // (§8.2.1), and the scope keeps an IE whose spare bits are set out of its row
        let key = (ie.ie_type, ie.instance & 0x0f);
        let (clause, kind) = match ie.ie_type {
            // A Private Extension of any instance is no IE of a table of its own.
            255 => return None,
            _ if ie.instance > 0x0f && table.row_of(key).is_some() => {
                ("8.2.1", DeviationKind::SpareBits)
            }
            known if ie_type_info(known).is_some() => {
                ("7.7.9", DeviationKind::Unexpected { ie: key })
            }
            _ => ("7.7.9", DeviationKind::UnknownType { ie: key }),
        };
        Some(Deviation::new(path, clause, kind))
    }
}
