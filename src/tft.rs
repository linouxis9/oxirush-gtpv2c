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

//! Traffic flow templates (TS 24.008, 10.5.6.12): the Bearer TFT (§8.19) and the TAD
//! (§8.20).

use alloc::vec::Vec;

use crate::Error;
use crate::check::{Deviation, DeviationKind, Path, refused};
use crate::ie::Codec;
use oxirush_utils::fields::Octets;

/// A packet filter of a traffic flow template.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PacketFilter<'a> {
    /// The identifier, 0 to 15.
    pub identifier: u8,
    /// The direction: 1 is downlink, 2 is uplink, 3 is both. 0 is for a filter of before
    /// Release 7, and when the template deletes packet filters.
    pub direction: u8,
    /// The spare bits beside them.
    pub spare: u8,
    /// The evaluation precedence, and the components of the filter as octets (TS 24.008,
    /// 10.5.6.12). `None` when the template deletes packet filters.
    pub filter: Option<(u8, Octets<'a>)>,
}

impl oxirush_utils::fields::IntoOwned for PacketFilter<'_> {
    type Owned = PacketFilter<'static>;
    fn into_owned(self) -> PacketFilter<'static> {
        PacketFilter {
            identifier: self.identifier,
            direction: self.direction,
            spare: self.spare,
            filter: self
                .filter
                .map(|(precedence, contents)| (precedence, contents.into_owned())),
        }
    }
}

impl PacketFilter<'_> {
    /// Reads the identifier, the direction and the spare bits.
    fn of(octet: u8, operation: u8) -> Self {
        let deletes = operation == DELETE_FILTERS;
        Self {
            identifier: octet & 0x0f,
            direction: if deletes { 0 } else { octet >> 4 & 0x03 },
            spare: if deletes { octet >> 4 } else { octet >> 6 },
            filter: None,
        }
    }

    /// The octet of the identifier, the direction and the spare bits.
    fn octet(&self, operation: u8) -> u8 {
        let spare_at = if operation == DELETE_FILTERS { 4 } else { 6 };
        self.spare << spare_at | self.direction << 4 | self.identifier
    }

    /// Copies the borrowed octets and returns a `PacketFilter<'static>`.
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> PacketFilter<'static> {
        oxirush_utils::fields::IntoOwned::into_owned(self)
    }
}

/// A [`PacketFilter`] that owns its octets, for a struct that keeps it.
pub type OwnedPacketFilter = PacketFilter<'static>;

/// A parameter of a traffic flow template.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TftParameter<'a> {
    /// The type of the parameter: 1 is an authorization token, 2 a flow identifier, 3 a
    /// packet filter identifier.
    pub identifier: u8,
    /// The contents.
    pub contents: Octets<'a>,
}

impl oxirush_utils::fields::IntoOwned for TftParameter<'_> {
    type Owned = TftParameter<'static>;
    fn into_owned(self) -> TftParameter<'static> {
        TftParameter {
            identifier: self.identifier,
            contents: self.contents.into_owned(),
        }
    }
}

impl TftParameter<'_> {
    /// Copies the borrowed octets and returns a `TftParameter<'static>`.
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> TftParameter<'static> {
        oxirush_utils::fields::IntoOwned::into_owned(self)
    }
}

/// A [`TftParameter`] that owns its octets, for a struct that keeps it.
pub type OwnedTftParameter = TftParameter<'static>;

macro_rules! template {
    ($($(#[$meta:meta])* $ty:ident $name:literal $clause:literal;)*) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, Default, PartialEq, Eq)]
        pub struct $ty<'a> {
            /// The operation: 1 creates a TFT, 2 deletes it, 3 adds packet filters, 4 replaces
            /// them, 5 deletes them, 6 does nothing.
            pub operation: u8,
            /// The packet filters, at most 15.
            pub filters: Vec<PacketFilter<'a>>,
            /// The parameters. `Some` sets the E bit.
            pub parameters: Option<Vec<TftParameter<'a>>>,
            /// The octets that follow.
            pub extra: Octets<'a>,
        }

        impl oxirush_utils::fields::IntoOwned for $ty<'_> {
            type Owned = $ty<'static>;
            fn into_owned(self) -> $ty<'static> {
                $ty {
                    operation: self.operation,
                    filters: self.filters.into_owned(),
                    parameters: self.parameters.into_owned(),
                    extra: self.extra.into_owned(),
                }
            }
        }

        impl $ty<'_> {
            #[doc = concat!("Copies the borrowed octets and returns the value as `", stringify!($ty), "<'static>`.")]
            #[doc(alias("to_owned", "owned", "keep"))]
            pub fn into_owned(self) -> $ty<'static> {
                oxirush_utils::fields::IntoOwned::into_owned(self)
            }
        }

        oxirush_utils::fields::__pastey::paste! {
            #[doc = concat!("[`", stringify!($ty), "`] with octets of its own, for a struct that keeps it.")]
            pub type [<Owned $ty>] = $ty<'static>;
        }

        impl<'a> Codec<'a> for $ty<'a> {
            type P = crate::Gtpv2c;

            fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(octets: &'i [u8]) -> Option<Self> {
                let (template, extra) = decode::<M>(octets)?;
                Some(Self { operation: template.0, filters: template.1, parameters: template.2, extra })
            }
            fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
                self.fits()?;
                encode(self.operation, &self.filters, self.parameters.as_deref(), &self.extra, out);
                Ok(())
            }
            fn encoded_len(&self) -> usize {
                let filters: usize = self.filters.iter().map(|f| 1 + f.filter.as_ref().map_or(0, |(_, c)| 2 + c.len())).sum();
                let parameters: usize = self.parameters.iter().flatten().map(|p| 2 + p.contents.len()).sum();
                1 + filters + parameters + self.extra.len()
            }

            fn check(&self, path: &Path<'_>, found: &mut Vec<Deviation>) {
                refused(path, $clause, self.fits(), found);
                // TS 24.008 §10.5.6.12 counts the IEI and length in its 257-octet limit.
                if self.encoded_len() > 255 {
                    let rule = DeviationKind::Rule("invalid length: expected at most 255 octets");
                    found.push(Deviation::new(path, $clause, rule));
                }
                check(self.operation, &self.filters, &self.extra, $clause, path, found);
            }
        }

        impl $ty<'_> {
            /// Whether the value fits its fields, and its packet filters are those of the operation.
            fn fits(&self) -> Result<(), Error> {
                fits(self.operation, &self.filters, self.parameters.as_deref(), &self.extra).map_err(|refusal| match refusal {
                    Refusal::TooLarge(field) => Error::FieldLength { ie: $name, field },
                    Refusal::Inconsistent(field) => Error::Inconsistent { ie: $name, field, clause: $clause },
                })
            }

            /// The names of its fields in its tree.
            pub(crate) const FIELDS: &'static [&'static str] = FIELDS;
            /// The members of its tree.
            pub(crate) const MEMBERS: &'static [&'static str] = FIELDS;
            /// What its tree takes.
            #[cfg(feature = "tree")]
            pub(crate) const TAKES: &'static oxirush_utils::tree::Takes = &oxirush_utils::tree::Takes::Members(None, &[]);
            /// Not compared with the specification by `tests/spec.rs`.
            #[doc(hidden)]
            #[cfg(feature = "spec")]
            pub const LAYOUT: Option<&'static oxirush_utils::fields::Layout> = None;
        }

        #[cfg(feature = "tree")]
        impl oxirush_utils::tree::Tree for $ty<'_> {
            const NAME: &'static str = $name;
            fn to_tree(&self) -> oxirush_utils::tree::Value {
                to_tree(self.operation, &self.filters, self.parameters.as_deref(), &self.extra)
            }
            fn from_tree(value: &oxirush_utils::tree::Value, reading: &mut oxirush_utils::tree::Reading) -> Result<Self, oxirush_utils::tree::Refused> {
                let (operation, filters, parameters, extra) = from_tree(value, reading)?;
                Ok(Self { operation, filters, parameters, extra })
            }
        }
    )*};
}

template! {
    /// EPS Bearer Level Traffic Flow Template (Bearer TFT) (§8.19).
    EpsBearerLevelTrafficFlowTemplate "EPS Bearer Level Traffic Flow Template (Bearer TFT)" "8.19";
    /// Traffic Aggregate Description (TAD) (§8.20).
    Tad "Traffic Aggregation Description (TAD)" "8.20";
}

const FIELDS: &[&str] = &[
    "TFT operation code",
    "Packet filters",
    "Parameters",
    "unknown octets",
];

/// This operation has only the identifiers of the packet filters.
const DELETE_FILTERS: u8 = 5;

type Template<'a> = (u8, Vec<PacketFilter<'a>>, Option<Vec<TftParameter<'a>>>);

fn decode<'i, 'o, M: oxirush_utils::fields::MakeOctets<'i, 'o>>(
    octets: &'i [u8],
) -> Option<(Template<'o>, Octets<'o>)> {
    let (&first, mut rest) = octets.split_first()?;
    let (operation, e, count) = (first >> 5, first & 0x10 != 0, first & 0x0f);
    let mut filters = Vec::new();
    for _ in 0..count {
        let (&identifier, after) = rest.split_first()?;
        rest = after;
        let mut filter = PacketFilter::of(identifier, operation);
        filter.filter = match operation {
            DELETE_FILTERS => None,
            _ => {
                let [precedence, length, after @ ..] = rest else {
                    return None;
                };
                let (contents, after) = after.split_at_checked(usize::from(*length))?;
                rest = after;
                Some((*precedence, M::octets(contents)))
            }
        };
        filters.push(filter);
    }
    let parameters = match e {
        true => {
            let mut parameters = Vec::new();
            while let [identifier, length, after @ ..] = rest {
                let (contents, after) = after.split_at_checked(usize::from(*length))?;
                parameters.push(TftParameter {
                    identifier: *identifier,
                    contents: M::octets(contents),
                });
                rest = after;
            }
            if !rest.is_empty() {
                return None;
            }
            Some(parameters)
        }
        false => None,
    };
    Some(((operation, filters, parameters), M::octets(rest)))
}

/// Why a template does not encode: the field that is too large, or that does not fit the
/// others.
enum Refusal {
    TooLarge(&'static str),
    Inconsistent(&'static str),
}

fn fits(
    operation: u8,
    filters: &[PacketFilter<'_>],
    parameters: Option<&[TftParameter<'_>]>,
    extra: &[u8],
) -> Result<(), Refusal> {
    use Refusal::{Inconsistent, TooLarge};
    let refuse = |refused: bool, refusal| if refused { Err(refusal) } else { Ok(()) };
    refuse(filters.len() > 15, TooLarge("Number of packet filters"))?;
    refuse(operation > 7, TooLarge("TFT operation code"))?;
    refuse(
        parameters.is_some() && !extra.is_empty(),
        Inconsistent("the octets after a parameters list"),
    )?;
    let deletes = operation == DELETE_FILTERS;
    for filter in filters {
        let most_spare = if deletes { 0x0f } else { 0x03 };
        let contents = filter.filter.as_ref().map_or(0, |(_, octets)| octets.len());
        refuse(
            filter.identifier > 0x0f,
            TooLarge("Packet filter identifier"),
        )?;
        refuse(filter.direction > 0x03, TooLarge("Packet filter direction"))?;
        refuse(filter.spare > most_spare, TooLarge("Spare"))?;
        refuse(contents > 0xff, TooLarge("Packet filter contents"))?;
        refuse(
            deletes && filter.direction != 0,
            Inconsistent("Packet filter direction"),
        )?;
        refuse(
            deletes == filter.filter.is_some(),
            Inconsistent("Packet filter contents"),
        )?;
    }
    let mut parameters = parameters.into_iter().flatten();
    refuse(
        parameters.any(|parameter| parameter.contents.len() > 0xff),
        TooLarge("Parameter contents"),
    )
}

/// Writes a template that [`fits`].
fn encode(
    operation: u8,
    filters: &[PacketFilter<'_>],
    parameters: Option<&[TftParameter<'_>]>,
    extra: &[u8],
    out: &mut Vec<u8>,
) {
    out.push(operation << 5 | u8::from(parameters.is_some()) << 4 | filters.len() as u8);
    for filter in filters {
        out.push(filter.octet(operation));
        if let Some((precedence, contents)) = &filter.filter {
            out.extend_from_slice(&[*precedence, contents.len() as u8]);
            out.extend_from_slice(contents);
        }
    }
    for parameter in parameters.into_iter().flatten() {
        out.extend_from_slice(&[parameter.identifier, parameter.contents.len() as u8]);
        out.extend_from_slice(&parameter.contents);
    }
    out.extend_from_slice(extra);
}

fn check(
    operation: u8,
    filters: &[PacketFilter<'_>],
    extra: &[u8],
    clause: &'static str,
    path: &Path<'_>,
    found: &mut Vec<Deviation>,
) {
    let rule = |what| Deviation::new(path, clause, DeviationKind::Rule(what));
    // The receiver ignores the whole IE
    if operation == 0 {
        return;
    }
    if operation == 7 {
        found.push(Deviation::new(
            path,
            clause,
            DeviationKind::ReservedValue {
                value: operation.into(),
            },
        ));
    }
    // Operations 2 and 6 have no packet filters. The others have at least one.
    match (operation, filters.is_empty()) {
        (2 | 6, false) => found.push(rule("unexpected packet filters: this operation has none")),
        (1 | 3 | 4 | 5, true) => found.push(rule(
            "missing packet filters: this operation needs at least 1",
        )),
        _ => {}
    }
    if !extra.is_empty() {
        found.push(rule("unexpected octets after the packet filters"));
    }
    if filters.iter().any(|filter| filter.spare != 0) {
        found.push(Deviation::new(path, clause, DeviationKind::SpareBits));
    }
}

#[cfg(feature = "tree")]
fn to_tree(
    operation: u8,
    filters: &[PacketFilter<'_>],
    parameters: Option<&[TftParameter<'_>]>,
    extra: &[u8],
) -> oxirush_utils::tree::Value {
    use oxirush_utils::tree::{self, Members, Value};
    let mut m = Members::new();
    m.put("TFT operation code", tree::unsigned(operation.into()));
    if !filters.is_empty() {
        let entries = filters.iter().map(|filter| {
            let mut e = Members::new();
            e.put(
                "Packet filter identifier",
                tree::unsigned(filter.identifier.into()),
            );
            if operation != DELETE_FILTERS {
                e.put(
                    "Packet filter direction",
                    tree::unsigned(filter.direction.into()),
                );
            }
            if filter.spare != 0 {
                e.put("Spare", tree::unsigned(filter.spare.into()));
            }
            if let Some((precedence, contents)) = &filter.filter {
                e.put(
                    "Packet filter evaluation precedence",
                    tree::unsigned((*precedence).into()),
                );
                e.put("Packet filter contents", tree::octets(contents));
            }
            e.finish()
        });
        m.put("Packet filters", Value::Array(entries.collect()));
    }
    if let Some(parameters) = parameters {
        let entries = parameters.iter().map(|parameter| {
            let mut e = Members::new();
            e.put(
                "Parameter identifier",
                tree::unsigned(parameter.identifier.into()),
            );
            e.put("Parameter contents", tree::octets(&parameter.contents));
            e.finish()
        });
        m.put("Parameters", Value::Array(entries.collect()));
    }
    if !extra.is_empty() {
        m.put("unknown octets", tree::octets(extra));
    }
    m.finish()
}

#[cfg(feature = "tree")]
#[allow(clippy::type_complexity)]
fn from_tree(
    value: &oxirush_utils::tree::Value,
    reading: &mut oxirush_utils::tree::Reading,
) -> Result<
    (
        u8,
        Vec<PacketFilter<'static>>,
        Option<Vec<TftParameter<'static>>>,
        Octets<'static>,
    ),
    oxirush_utils::tree::Refused,
> {
    let read = reading.members(value, FIELDS)?;
    let operation = reading.member(&read, "TFT operation code", |v, r| r.unsigned(v, 0, 7))? as u8;
    const FILTER: &[&str] = &[
        "Packet filter identifier",
        "Spare",
        "Packet filter direction",
        "Packet filter evaluation precedence",
        "Packet filter contents",
    ];
    // The identifier has 4 spare bits, or 2 beside the direction
    let (known, most) = match operation {
        DELETE_FILTERS => (&FILTER[..2], 15),
        _ => (FILTER, 3),
    };
    let filters = reading
        .optional(&read, "Packet filters", |v, r| {
            r.list(v, |e, r| {
                let f = r.members(e, known)?;
                let identifier =
                    r.member(&f, "Packet filter identifier", |v, r| r.unsigned(v, 0, 15))? as u8;
                let spare = r
                    .optional(&f, "Spare", |v, r| r.unsigned(v, 0, most))?
                    .unwrap_or(0) as u8;
                if operation == DELETE_FILTERS {
                    return Ok(PacketFilter {
                        identifier,
                        direction: 0,
                        spare,
                        filter: None,
                    });
                }
                let direction = r
                    .optional(&f, "Packet filter direction", |v, r| r.unsigned(v, 0, 3))?
                    .unwrap_or(0) as u8;
                let precedence =
                    r.optional(&f, "Packet filter evaluation precedence", |v, r| {
                        r.unsigned(v, 0, 255)
                    })?;
                let contents = r.optional(&f, "Packet filter contents", |v, r| r.octets(v))?;
                let filter = match (precedence, contents) {
                    (Some(precedence), contents) => {
                        Some((precedence as u8, contents.unwrap_or_default().into()))
                    }
                    (None, None) => None,
                    (None, Some(_)) => {
                        return Err(r.refuse(
                            oxirush_utils::tree::ErrorKind::Value,
                            "expected a precedence with the contents",
                        ));
                    }
                };
                Ok(PacketFilter {
                    identifier,
                    direction,
                    spare,
                    filter,
                })
            })
        })?
        .unwrap_or_default();
    let parameters = reading.optional(&read, "Parameters", |v, r| {
        r.list(v, |e, r| {
            let p = r.members(e, &["Parameter identifier", "Parameter contents"])?;
            Ok(TftParameter {
                identifier: r.member(&p, "Parameter identifier", |v, r| r.unsigned(v, 0, 255))?
                    as u8,
                contents: r
                    .member(&p, "Parameter contents", |v, r| r.octets(v))?
                    .into(),
            })
        })
    })?;
    let extra = reading
        .optional(&read, "unknown octets", |v, r| r.octets(v))?
        .unwrap_or_default()
        .into();
    Ok((operation, filters, parameters, extra))
}
