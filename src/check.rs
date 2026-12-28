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

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::Error;
use crate::enums::CauseValue;
use crate::ie::{Codec, IeType, RawIe};
use crate::table::{Interfaces, Presence, Row, Table, ie_type_info};
use crate::values_hand::{Cause, OffendingIe};
use oxirush_utils::tables::{Entry, Raw as _, Scope, TableFinding, each_entry};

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
    /// The Cause that the receiver answers with, if it must reject the message.
    ///
    /// `None` in a response and in a message that has no answer, and if the receiver ignores
    /// the problem or discards the message ([`Version`](DeviationKind::Version),
    /// [`UnknownMessage`](DeviationKind::UnknownMessage)).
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
    /// An IE has a length of 0.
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
    /// An IE appears more often than its table allows. The receiver ignores those
    /// after the allowed number.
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
    /// An IE is present, and its condition does not hold.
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
    /// An IE has fewer octets than Table 8.1-1 requires (§7.7.7).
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
    /// The message has another version of GTP. The receiver discards it, and answers a
    /// version above 2 with a Version Not Supported Indication (§7.7.2).
    Version {
        /// The version of the message.
        found: u8,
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
    /// A field is too large to encode, in a message that you built.
    TooLarge {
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

    /// The place of the deviation in the result of `check()`: those with a Cause first, in
    /// the order of the clauses of the error handling, which apply "in decreasing priority"
    /// (§7.7.1).
    pub(crate) fn priority(&self) -> u8 {
        match self.cause {
            None => 4,
            Some(_) if self.clause == "7.7.3" => 0,
            // §7.7.6
            Some(CauseValue::MandatoryIeMissing | CauseValue::ConditionalIeMissing) => 1,
            // §7.7.7
            Some(CauseValue::InvalidLength) => 2,
            // §7.7.8
            Some(_) => 3,
        }
    }

    /// Gives a wrong TFT or TAD its own Cause (§7.7.11). Another operation than the expected
    /// one is a semantic error, and wrong coding a syntactic one (TS 24.301, 6.4.2.4 and
    /// 6.5.4.4).
    pub(crate) fn set_filter_cause(&mut self) {
        use CauseValue::*;
        if self.cause != Some(MandatoryIeIncorrect) {
            return;
        }
        let semantic = matches!(self.kind, DeviationKind::ReservedValue { .. });
        self.cause = Some(match (self.offending_ie(), semantic) {
            (Some((84, _)), true) => SemanticErrorInTheTftOperation,
            (Some((84, _)), false) => SyntacticErrorInTheTftOperation,
            (Some((85, _)), true) => SemanticErrorInTheTadOperation,
            (Some((85, _)), false) => SyntacticErrorInTheTadOperation,
            _ => return,
        });
    }

    /// Returns the Cause of the answer, with the IE that is missing or wrong.
    ///
    /// Give it to `rejected()` of the response, such as
    /// [`CreateSessionResponse::rejected`](crate::CreateSessionResponse::rejected). `None`
    /// if [`cause`](Self::cause) is `None`.
    pub fn answer(&self) -> Option<Cause> {
        let offending = self.offending_ie().and_then(|(ie_type, instance)| {
            let ie_type = u8::try_from(ie_type).ok()?;
            Some(OffendingIe::new(ie_type, instance & 0x0f))
        });
        Some(Cause {
            offending_ie: offending,
            ..Cause::new(self.cause?)
        })
    }

    /// Returns the type and the instance of the IE that is missing or wrong, which
    /// [`answer`](Self::answer) has.
    pub fn offending_ie(&self) -> Option<(u16, u8)> {
        let ie = match self.kind {
            DeviationKind::MandatoryMissing { ie }
            | DeviationKind::MandatoryIncorrect { ie }
            | DeviationKind::NullLength { ie }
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
                write!(f, "missing mandatory {}", name(*ie))
            }
            DeviationKind::MandatoryIncorrect { ie } => {
                write!(f, "invalid mandatory {}", name(*ie))
            }
            DeviationKind::ConditionalMissing { ie } => {
                write!(f, "missing conditional {}", name(*ie))
            }
            DeviationKind::ConditionalIncorrect { ie } => {
                write!(f, "invalid conditional {}", name(*ie))
            }
            DeviationKind::NullLength { ie } => {
                write!(f, "{} has no content", name(*ie))
            }
            DeviationKind::Incorrect { ie } => {
                write!(f, "invalid {}, which the receiver ignores", name(*ie))
            }
            DeviationKind::Repeated { ie } => {
                write!(f, "repeated {}", name(*ie))
            }
            DeviationKind::Unexpected { ie } => write!(f, "unexpected {}", name(*ie)),
            DeviationKind::Excluded { ie } => {
                write!(f, "unexpected {}: its condition is not met", name(*ie))
            }
            DeviationKind::WithRejection { ie } => {
                write!(f, "unexpected {} in a rejection", name(*ie))
            }
            DeviationKind::InvalidLength { ie } => write!(f, "wrong Length of {}", name(*ie)),
            DeviationKind::FixedLength { ie, length } => {
                write!(f, "{} too short: only {length} octets", name(*ie))
            }
            DeviationKind::UnknownType { ie } => {
                write!(f, "unknown IE type {}", ie.0)
            }
            DeviationKind::UnknownMessage { message_type } => {
                write!(f, "unknown message type {message_type}")
            }
            DeviationKind::Version { found } => {
                write!(f, "invalid version: expected 2, found {found}")
            }
            DeviationKind::SpareBits => write!(f, "spare bits are not 0"),
            DeviationKind::SpareValue { value } => write!(f, "spare value {value}"),
            DeviationKind::ReservedValue { value } => write!(f, "reserved value {value}"),
            DeviationKind::ReadAs { value, read } => {
                write!(f, "value {value} must not be sent, and is read as {read}")
            }
            DeviationKind::Inconsistent { field } => {
                write!(
                    f,
                    "{field} does not match the flags or other fields of its IE"
                )
            }
            DeviationKind::TooLarge { field } => write!(f, "{field} is too large to encode"),
            DeviationKind::Rule(rule) => write!(f, "{rule}"),
        }?;
        write!(f, " (TS 29.274 {}", self.clause)?;
        if let Some(cause) = self.cause {
            write!(f, ", answered with \"{cause}\"")?;
        }
        write!(f, ") at {}", self.path)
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

    /// The Cause of an answer to a mandatory or conditional IE of the scope that has fewer
    /// octets than its fixed number (§7.7.7).
    fn too_short(self) -> Option<CauseValue> {
        self.cause(false).and(Some(CauseValue::InvalidLength))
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
/// bits by §8.1.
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
/// invalid value gets the Cause of a mandatory or conditional IE (§7.7.7, §7.7.8). Spare
/// values and spare bits get none.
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
                | DeviationKind::TooLarge { .. }
                | DeviationKind::Rule(_)
        );
        if invalid && matches!(presence, Presence::Mandatory | Presence::Conditional) {
            deviation.cause = match deviation.kind {
                DeviationKind::FixedLength { .. } => context.too_short(),
                _ => context.cause(false),
            };
        }
    }
}

/// Removes the deviations of the missing IEs of a grouped IE whose Cause rejects: it needs no
/// other IE (§6.1.1).
#[cold]
fn forgive_missing<'a, S: Scope<'a, P = crate::Gtpv2c>>(
    scope: &S,
    path: &Path<'_>,
    found: &mut Vec<Deviation>,
    from: usize,
) {
    let grouped = matches!(path, Path::Row { .. });
    if !grouped || !cause_of(scope).is_some_and(CauseValue::rejects) {
        return;
    }
    let own = found.split_off(from);
    found.extend(own.into_iter().filter(|deviation| {
        let (DeviationKind::MandatoryMissing { ie } | DeviationKind::ConditionalMissing { ie }) =
            deviation.kind
        else {
            return true;
        };
        // An IE of a grouped IE in the scope has a longer path
        let of_scope = S::TABLE.row_of(ie).is_some_and(|row| {
            let parent = path;
            let (row, nth) = (row.name, None);
            deviation.path == format!("{}", Path::Row { parent, row, nth })
        });
        !of_scope || ie.0 == 2
    }));
}

/// Reports the IEs of the table that have spare bits beside their instance. The receiver
/// ignores the bits, and reads the IEs (§8.1).
#[cold]
fn spare_bits<'a, S: Scope<'a, P = crate::Gtpv2c>>(
    scope: &S,
    path: &Path<'_>,
    found: &mut Vec<Deviation>,
) {
    let mut report = |path: &dyn fmt::Display| {
        found.push(Deviation::new(path, "8.2.1", DeviationKind::SpareBits));
    };
    for row in S::TABLE.rows {
        let mut position = 0;
        each_entry(scope, row.key, |entry| {
            if let Entry::Value { header_key, .. } = entry
                && header_key != row.key
            {
                report(&Path::Row {
                    parent: path,
                    row: row.name,
                    nth: row.is_list().then_some(position),
                });
            }
            position += 1;
        });
    }
    let raws = scope.raw();
    let has_spare = |ie: &RawIe| ie.spare != 0 && S::TABLE.row_of(ie.key()).is_some();
    if raws.iter().any(has_spare) {
        let positions = oxirush_utils::tables::kept_positions(scope);
        for (at, _) in raws.iter().enumerate().filter(|(_, ie)| has_spare(ie)) {
            report(&oxirush_utils::tables::kept_path(
                scope, &positions, at, path,
            ));
        }
    }
}

/// The value of the Cause of a grouped IE.
fn cause_of<'a, S: Scope<'a, P = crate::Gtpv2c>>(scope: &S) -> Option<CauseValue> {
    S::TABLE.row_of((2, 0))?;
    let mut ie = Vec::new();
    scope.emit((2, 0), 0, &mut ie).ok()?;
    Some(CauseValue::from_value(*ie.get(4)?))
}

/// The IEs that are kept as octets because they have fewer than the table of the IE types
/// says (§7.7.7), or none (§7.7.8). The check of the table calls the first incorrect, and
/// says nothing of an empty IE that is not mandatory.
#[cold]
fn too_short_ies<'a, S: Scope<'a, P = crate::Gtpv2c>>(
    scope: &S,
    path: &Path<'_>,
    context: Context,
    found: &mut Vec<Deviation>,
    from: usize,
) {
    let short_row = |ie: &RawIe| {
        let needed = needed_octets(ie.ie_type, &ie.octets).unwrap_or(1);
        let short = ie.octets.len() < needed && ie.has_true_length();
        short.then(|| S::TABLE.row_of(ie.key())).flatten()
    };
    let raws = scope.raw();
    if !raws.iter().any(|ie| short_row(ie).is_some()) {
        return;
    }
    let mut at_path: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (at, deviation) in found.iter().enumerate().skip(from) {
        at_path.entry(deviation.path.clone()).or_default().push(at);
    }
    let positions = oxirush_utils::tables::kept_positions(scope);
    for (at, ie) in raws.iter().enumerate() {
        let Some(row) = short_row(ie) else { continue };
        let (key, length) = (ie.key(), ie.octets.len());
        let empty = needed_octets(ie.ie_type, &ie.octets).is_none();
        let here = oxirush_utils::tables::kept_path(scope, &positions, at, path);
        // The path of a mandatory IE has no position
        let alone = Path::Row {
            parent: path,
            row: row.name,
            nth: None,
        };
        let alone = format!("{alone}");
        let told_here = at_path.get(&here).map_or(&[][..], |told| told);
        let told_alone = at_path.get(&alone).map_or(&[][..], |told| told);
        let kind = |at: &usize| &found[*at].kind;
        let mut told = told_here.iter().chain(told_alone);
        if let Some(&told) = told.find(|at| incorrect(kind(at))) {
            let told = &mut found[told];
            told.kind = DeviationKind::FixedLength { ie: key, length };
            told.clause = "7.7.7";
            told.cause = told.cause.and(Some(CauseValue::InvalidLength));
            continue;
        }
        let repeated = |at: &usize| matches!(kind(at), DeviationKind::Repeated { .. });
        let null = |at: &usize| matches!(kind(at), DeviationKind::NullLength { .. });
        if told_here.iter().any(repeated) || told_alone.iter().any(null) {
            continue;
        }
        let presence = oxirush_utils::tables::presence(row, context);
        let needed = matches!(presence, Presence::Mandatory | Presence::Conditional);
        let (clause, kind, cause) = match empty {
            true => (
                "7.7.8",
                DeviationKind::NullLength { ie: key },
                context.cause(false),
            ),
            false => (
                "7.7.7",
                DeviationKind::FixedLength { ie: key, length },
                context.too_short(),
            ),
        };
        let mut deviation = Deviation::new(&here, clause, kind);
        deviation.cause = cause.filter(|_| needed);
        found.push(deviation);
    }
}

/// Check the redundant PDN Type in a Create Session Request. Note 1 of
/// Table 7.2.1-1 permits the receiver to ignore it, so neither deviation
/// requires a rejection.
pub(crate) fn pdn_type(request: &crate::CreateSessionRequest<'_>, found: &mut Vec<Deviation>) {
    use crate::InterfaceType::{S2aTwanGtpC, S2bEpdgGtpC};
    let Some(kind) = request.pdn_type.as_ref().map(|pdn| pdn.value) else {
        return;
    };
    let sender = request
        .sender_f_teid_for_control_plane
        .as_ref()
        .map(|sender| sender.interface_type);
    let problem = if matches!(sender, Some(S2aTwanGtpC | S2bEpdgGtpC)) {
        DeviationKind::Excluded { ie: (99, 0) }
    } else if let Some(paa) = &request.pdn_address_allocation
        && kind.value() != paa.pdn_type.value()
        && kind.name().is_some()
        && paa.pdn_type.name().is_some()
    {
        DeviationKind::Rule("PDN Type differs from the PDN type in the PAA")
    } else {
        return;
    };
    found.push(Deviation::new("/gtpv2c/PDN Type", "Table 7.2.1-1", problem));
}

/// The PDN and bearer groups have the same types and instances in
/// Forward Relocation Requests and Context Responses.
fn group_path<'p>(
    parent: &'p Path<'p>,
    table: &'static Table,
    ie_type: u16,
    index: usize,
) -> Path<'p> {
    Path::Row {
        parent,
        row: table.row_of((ie_type, 0)).expect("PDN or bearer").name,
        nth: Some(index),
    }
}

/// On N26 the source AMF supplies a zero SGW address. The endpoint
/// chooses a reserved TEID (Tables 7.3.1-1, 7.3.1-3 and 7.3.6-3).
fn sgw_address(
    endpoint: &Option<crate::FTeid>,
    instance: u8,
    parent: &Path<'_>,
    table: &'static Table,
    context: Context,
    found: &mut Vec<Deviation>,
) {
    let Some(endpoint) = endpoint else { return };
    if endpoint.ipv4.is_none_or(|ip| ip.is_unspecified())
        && endpoint.ipv6.is_none_or(|ip| ip.is_unspecified())
    {
        return;
    }
    let key = (87, instance);
    let row = table.row_of(key).expect("SGW F-TEID").name;
    let path = Path::Row {
        parent,
        row,
        nth: None,
    };
    let rule = DeviationKind::Rule("expected a zero SGW address from an AMF on N26");
    let mut wrong = Deviation::new(path, table.id, rule);
    wrong.cause = context.cause(false);
    wrong.ie = Some(key);
    found.push(wrong);
}

pub(crate) fn sgw_addresses(body: &crate::Body<'_>, context: Context, found: &mut Vec<Deviation>) {
    use crate::{Body, InterfaceType};
    let root = Path::Root("/gtpv2c");
    match body {
        Body::ForwardRelocationRequest(request)
            if request
                .sender_f_teid_for_control_plane
                .as_ref()
                .is_some_and(|sender| sender.interface_type == InterfaceType::N26AmfGtpC) =>
        {
            let table = crate::ForwardRelocationRequest::TABLE;
            let pdn_table = <crate::PdnConnectionInForwardRelocationRequest as Scope>::TABLE;
            let bearer_table = <crate::BearerContextInForwardRelocationRequest as Scope>::TABLE;
            sgw_address(
                &request.sgw_s11_s4_ip_address_and_teid_for_control_plane,
                1,
                &root,
                table,
                context,
                found,
            );
            for (p, pdn) in request
                .mme_sgsn_amf_ue_eps_pdn_connections
                .iter()
                .enumerate()
            {
                let pdn_path = group_path(&root, table, 109, p);
                for (b, bearer) in pdn.bearer_contexts.iter().enumerate() {
                    let path = group_path(&pdn_path, pdn_table, 93, b);
                    let endpoint = &bearer.sgw_s1_s4_s12_ip_address_and_teid_for_user_plane;
                    sgw_address(endpoint, 0, &path, bearer_table, context, found);
                }
            }
        }
        Body::ContextResponse(response) if crate::registry::old_amf(response) => {
            let table = crate::ContextResponse::TABLE;
            let pdn_table = <crate::PdnConnectionInContextResponse as Scope>::TABLE;
            let bearer_table = <crate::BearerContextInContextResponse as Scope>::TABLE;
            for (p, pdn) in response
                .mme_sgsn_amf_ue_eps_pdn_connections
                .iter()
                .enumerate()
            {
                let pdn_path = group_path(&root, table, 109, p);
                for (b, bearer) in pdn.bearer_contexts.iter().enumerate() {
                    let path = group_path(&pdn_path, pdn_table, 93, b);
                    let endpoint = &bearer.sgw_s1_s4_s12_s11_ip_address_and_teid_for_user_plane;
                    // The restoration exception applies only to MME/S4-SGSN.
                    // An undecodable F-TEID is already present.
                    if endpoint.is_none() && !bearer.raw.iter().any(|ie| ie.key() == (87, 0)) {
                        let row = bearer_table.row_of((87, 0)).expect("SGW F-TEID").name;
                        let path = Path::Row {
                            parent: &path,
                            row,
                            nth: None,
                        };
                        let kind = DeviationKind::ConditionalMissing { ie: (87, 0) };
                        found.push(Deviation::new(path, "7.7.6", kind));
                    }
                    sgw_address(endpoint, 0, &path, bearer_table, context, found);
                }
            }
        }
        _ => {}
    }
}

/// The deviation of a value that does not encode, if there is one.
pub(crate) fn refused(
    path: &Path<'_>,
    clause: &'static str,
    encoded: Result<(), Error>,
    found: &mut Vec<Deviation>,
) {
    let kind = match encoded {
        Ok(()) => return,
        Err(Error::Inconsistent { field, .. }) => DeviationKind::Inconsistent { field },
        Err(Error::FieldLength { field, .. }) => DeviationKind::TooLarge { field },
        Err(_) => DeviationKind::Rule("the value does not encode"),
    };
    found.push(Deviation::new(path, clause, kind));
}

/// Whether the value of an IE does not decode.
fn incorrect(kind: &DeviationKind) -> bool {
    matches!(
        kind,
        DeviationKind::MandatoryIncorrect { .. }
            | DeviationKind::ConditionalIncorrect { .. }
            | DeviationKind::Incorrect { .. }
    )
}

/// The number of octets that an IE of this type has at least (Table 8.1-1).
fn fixed_octets(ie_type: u16) -> Option<u16> {
    match ie_type {
        // Figure 8.38-5 requires octets 5 to 45, three length octets
        // and the access restrictions, even with no optional fields.
        107 => Some(45),
        _ => ie_type_info(ie_type)?.fixed,
    }
}

/// The number of octets that this IE has at least. An F-TEID has 9, 21 or 25: its flags say
/// which (§8.22).
fn needed_octets(ie_type: u16, octets: &[u8]) -> Option<usize> {
    match (ie_type, octets.first().map(|flags| flags >> 6)) {
        (87, Some(0b11)) => Some(25),
        (87, Some(0b01)) => Some(21),
        _ => fixed_octets(ie_type).map(usize::from),
    }
}

/// The IE types that every rejection can have beside the Cause (§6.1.1): PCO, Recovery,
/// ULI, Load and Overload Control Information, Bearer Context and LDN.
const WITH_REJECTION: [u16; 7] = [78, 3, 86, 181, 180, 93, 151];

/// The other IE types that one kind of rejection can have (§6.1.1), by the table of its
/// message.
const WITH_TABLE: [(&str, u16); 11] = [
    ("Table 7.3.2-1", 119),
    ("Table 7.2.11.2-1", 154),
    ("Table 7.2.11.2-1", 1),
    ("Table 7.2.2-1", 156),
    ("Table 7.3.15-1", 1),
    ("Table 7.3.15-1", 75),
    ("Table 7.3.6-1", 1),
    ("Table 7.3.22-1", 1),
    ("Table 7.2.4-1", 172),
    ("Table 7.2.16-1", 172),
    ("Table 7.2.10.2-1", 172),
];

/// Whether a response with a rejection Cause may have the IEs of a row.
fn with_rejection(table: &str, row: &Row) -> bool {
    let ie_type = row.key.0;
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
        Some(_) => needed.min(usize::from(row.key.0 == 2)),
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
            TableFinding::NullLength(ie) => {
                let kind = DeviationKind::NullLength { ie };
                match fixed_octets(ie.0) {
                    Some(1..) => ("7.7.7", kind, context.too_short()),
                    _ => ("7.7.8", kind, context.cause(false)),
                }
            }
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
        let key = row.key;
        let fixed = T::FIXED.or_else(|| fixed_octets(T::IE_TYPE));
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

    #[inline]
    fn check_scope_more<'a, S: oxirush_utils::tables::Scope<'a, P = Self>>(
        scope: &S,
        path: &Path<'_>,
        context: Context,
        found: &mut Vec<Deviation>,
        from: usize,
    ) {
        if found.len() > from {
            forgive_missing(scope, path, found, from);
        }
        if !scope.raw().is_empty() {
            too_short_ies(scope, path, context, found, from);
        }
        if !scope.order().is_empty() || !scope.raw().is_empty() {
            spare_bits(scope, path, found);
        }
    }

    fn unexpected(
        path: &str,
        _table: &'static Table,
        ie: &RawIe,
        _context: Context,
    ) -> Option<Deviation> {
        let key = ie.key();
        let (clause, kind) = match ie.ie_type {
            // A Private Extension of any instance is no IE of a table of its own.
            255 => return None,
            known if ie_type_info(known).is_some() => {
                ("7.7.9", DeviationKind::Unexpected { ie: key })
            }
            _ => ("7.7.9", DeviationKind::UnknownType { ie: key }),
        };
        Some(Deviation::new(path, clause, kind))
    }
}
