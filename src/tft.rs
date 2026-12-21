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
use crate::check::{Deviation, DeviationKind, Path};
use crate::ie::Codec;
use oxirush_utils::fields::Octets;

/// A packet filter of a traffic flow template.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PacketFilter<'a> {
    /// The octet with the identifier (bits 4 to 1), the direction (bits 6 and 5) and spare
    /// bits.
    pub identifier: u8,
    /// The evaluation precedence and the contents. `None` when the template deletes packet
    /// filters.
    pub filter: Option<(u8, Octets<'a>)>,
}

impl oxirush_utils::fields::IntoOwned for PacketFilter<'_> {
    type Owned = PacketFilter<'static>;
    fn into_owned(self) -> PacketFilter<'static> {
        PacketFilter {
            identifier: self.identifier,
            filter: self
                .filter
                .map(|(precedence, contents)| (precedence, contents.into_owned())),
        }
    }
}

impl PacketFilter<'_> {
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
            #[doc = concat!("Copies the borrowed octets and returns a `", stringify!($ty), "<'static>`.")]
            #[doc(alias("to_owned", "owned", "keep"))]
            pub fn into_owned(self) -> $ty<'static> {
                oxirush_utils::fields::IntoOwned::into_owned(self)
            }
        }

        oxirush_utils::fields::__pastey::paste! {
            #[doc = concat!("A [`", stringify!($ty), "`] that owns its octets, for a struct that keeps it.")]
            pub type [<Owned $ty>] = $ty<'static>;
        }

        impl<'a> Codec<'a> for $ty<'a> {
            type P = crate::Gtpv2c;

            fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(octets: &'i [u8]) -> Option<Self> {
                let (template, extra) = decode::<M>(octets)?;
                Some(Self { operation: template.0, filters: template.1, parameters: template.2, extra })
            }
            fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
                encode($name, self.operation, &self.filters, self.parameters.as_deref(), &self.extra, out)
            }
            fn encoded_len(&self) -> usize {
                let filters: usize = self.filters.iter().map(|f| 1 + f.filter.as_ref().map_or(0, |(_, c)| 2 + c.len())).sum();
                let parameters: usize = self.parameters.iter().flatten().map(|p| 2 + p.contents.len()).sum();
                1 + filters + parameters + self.extra.len()
            }

            fn check(&self, path: &Path<'_>, found: &mut Vec<Deviation>) {
                check(self.operation, &self.filters, $clause, path, found);
            }
        }

        impl $ty<'_> {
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
        let filter = match operation {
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
        filters.push(PacketFilter { identifier, filter });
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

fn encode(
    name: &'static str,
    operation: u8,
    filters: &[PacketFilter<'_>],
    parameters: Option<&[TftParameter<'_>]>,
    extra: &[u8],
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let count = u8::try_from(filters.len()).ok().filter(|count| *count < 16);
    let count = count.ok_or(Error::FieldLength {
        ie: name,
        field: "Number of packet filters",
    })?;
    if operation > 7 {
        return Err(Error::FieldLength {
            ie: name,
            field: "TFT operation code",
        });
    }
    let inconsistent = |field| Error::Inconsistent {
        ie: name,
        field,
        clause: "TS 24.008 10.5.6.12",
    };
    if parameters.is_some() && !extra.is_empty() {
        return Err(inconsistent("the octets after a parameters list"));
    }
    out.push(operation << 5 | u8::from(parameters.is_some()) << 4 | count);
    for filter in filters {
        out.push(filter.identifier);
        match (&filter.filter, operation) {
            (None, DELETE_FILTERS) => {}
            (Some((precedence, contents)), operation) if operation != DELETE_FILTERS => {
                let length = u8::try_from(contents.len()).map_err(|_| Error::FieldLength {
                    ie: name,
                    field: "Packet filter contents",
                })?;
                out.extend_from_slice(&[*precedence, length]);
                out.extend_from_slice(contents);
            }
            _ => return Err(inconsistent("a packet filter of another operation")),
        }
    }
    for parameter in parameters.into_iter().flatten() {
        let length = u8::try_from(parameter.contents.len()).map_err(|_| Error::FieldLength {
            ie: name,
            field: "Parameter contents",
        })?;
        out.extend_from_slice(&[parameter.identifier, length]);
        out.extend_from_slice(&parameter.contents);
    }
    out.extend_from_slice(extra);
    Ok(())
}

fn check(
    operation: u8,
    filters: &[PacketFilter<'_>],
    clause: &'static str,
    path: &Path<'_>,
    found: &mut Vec<Deviation>,
) {
    let rule = |what| Deviation::new(path, clause, DeviationKind::Rule(what));
    if !(1..=6).contains(&operation) {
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
    let spare = filters.iter().any(|filter| match operation {
        DELETE_FILTERS => filter.identifier > 0x0f,
        _ => filter.identifier > 0x3f,
    });
    if spare {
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
                tree::unsigned((filter.identifier & 0x0f).into()),
            );
            if operation != DELETE_FILTERS {
                e.put(
                    "Packet filter direction",
                    tree::unsigned((filter.identifier >> 4 & 0x03).into()),
                );
            }
            let spare = if operation == DELETE_FILTERS {
                filter.identifier >> 4
            } else {
                filter.identifier >> 6
            };
            if spare != 0 {
                e.put("Spare", tree::unsigned(spare.into()));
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
        "Packet filter direction",
        "Spare",
        "Packet filter evaluation precedence",
        "Packet filter contents",
    ];
    let filters = reading
        .optional(&read, "Packet filters", |v, r| {
            r.list(v, |e, r| {
                let f = r.members(e, FILTER)?;
                let id =
                    r.member(&f, "Packet filter identifier", |v, r| r.unsigned(v, 0, 15))? as u8;
                let direction = r
                    .optional(&f, "Packet filter direction", |v, r| r.unsigned(v, 0, 3))?
                    .unwrap_or(0) as u8;
                let spare = r
                    .optional(&f, "Spare", |v, r| r.unsigned(v, 0, 15))?
                    .unwrap_or(0) as u8;
                let precedence =
                    r.optional(&f, "Packet filter evaluation precedence", |v, r| {
                        r.unsigned(v, 0, 255)
                    })?;
                let contents = r.optional(&f, "Packet filter contents", |v, r| r.octets(v))?;
                let identifier = match operation {
                    DELETE_FILTERS => spare << 4 | id,
                    _ => spare << 6 | direction << 4 | id,
                };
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
                Ok(PacketFilter { identifier, filter })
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
