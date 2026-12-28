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

//! User Location Information (§8.21).

use alloc::vec::Vec;

use crate::Error;
use crate::check::{Deviation, DeviationKind, Path, refused};
use crate::ie::Codec;
use oxirush_utils::fields::{Extra, PlmnId};

/// A location in a [`Uli`], such as a TAI or an ECGI.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Location {
    /// The PLMN.
    pub plmn: PlmnId,
    /// The first code: the LAC of a CGI, SAI, RAI or LAI, the TAC of a TAI, the ECI of an
    /// ECGI, or an eNodeB ID.
    pub code: u32,
    /// The second code: the CI of a CGI, the SAC of a SAI, or the RAC of an RAI. 0 for the
    /// others.
    pub second: u16,
    /// The SMeNB flag of an Extended Macro eNodeB ID (§8.21.8).
    /// A short ID has 18 bits and a long ID has 21. Leave this false for other locations.
    pub smenb: bool,
    /// The spare bits above the code, including the three ignored bits of a short ID.
    /// For an RAI, each set bit represents a zero in the final octet.
    pub spare: u8,
}

impl Location {
    /// Creates a location from its PLMN and its first code, such as the TAC of a TAI.
    pub fn new(plmn: impl Into<PlmnId>, code: u32) -> Self {
        Self {
            plmn: plmn.into(),
            code,
            ..Self::default()
        }
    }
}

/// What a [`Location`] is. Its number is the place in [`Uli::locations`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocationKind {
    /// CGI: a cell of GSM.
    Cgi,
    /// SAI: a service area of UTRAN.
    Sai,
    /// RAI: a routing area.
    Rai,
    /// TAI: a tracking area.
    Tai,
    /// ECGI: a cell of E-UTRAN.
    Ecgi,
    /// LAI: a location area.
    Lai,
    /// Macro eNodeB ID.
    MacroEnodeB,
    /// Extended Macro eNodeB ID.
    ExtendedMacroEnodeB,
}

/// The place of the RAI in [`KINDS`]. Its second code has one octet, and the octet after it
/// is all 1's (§8.21.3).
const RAI: usize = LocationKind::Rai as usize;
const EXTENDED: usize = LocationKind::ExtendedMacroEnodeB as usize;

/// Widths of the first code and the spare field, excluding SMeNB.
fn widths(at: usize, smenb: bool) -> (u32, u32) {
    let (_, size, _, second, bits) = KINDS[at];
    match at {
        RAI => (bits, 8),
        EXTENDED if smenb => (18, 5),
        EXTENDED => (bits, 2),
        _ if second.is_some() => (bits, 0),
        _ => (bits, 8 * size as u32 - bits),
    }
}

/// The kinds of locations, in the order of their flags: the name, the octets after the PLMN,
/// the names of the codes, and the bits of the first code.
const KINDS: [(&str, usize, &str, Option<&str>, u32); 8] = [
    ("CGI", 4, "LAC", Some("CI"), 16),
    ("SAI", 4, "LAC", Some("SAC"), 16),
    ("RAI", 4, "LAC", Some("RAC"), 16),
    ("TAI", 2, "TAC", None, 16),
    ("ECGI", 4, "ECI", None, 28),
    ("LAI", 2, "LAC", None, 16),
    ("Macro eNodeB ID", 3, "Macro eNodeB ID", None, 20),
    (
        "Extended Macro eNodeB ID",
        3,
        "Extended Macro eNodeB ID",
        None,
        21,
    ),
];

/// User Location Information (ULI) (§8.21): where the UE is.
///
/// ```
/// use oxirush_gtpv2c::{LocationKind, Plmn, Uli};
///
/// let plmn = Plmn::new("208", "93")?;
/// let uli = Uli::default().with_tai(plmn, 1).with_ecgi(plmn, 0x101);
/// assert_eq!(uli.get(LocationKind::Tai).map(|tai| tai.code), Some(1));
/// # Ok::<(), oxirush_gtpv2c::identity::Error>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uli {
    /// The locations, in the order of their flags: CGI, SAI, RAI, TAI, ECGI, LAI, Macro
    /// eNodeB ID and Extended Macro eNodeB ID.
    pub locations: [Option<Location>; 8],
    /// Octets of a later release.
    pub extra: Extra,
}

impl Uli {
    /// Returns the location of this kind.
    pub fn get(&self, kind: LocationKind) -> Option<&Location> {
        self.locations[kind as usize].as_ref()
    }

    /// Adds a location, or replaces the location of the same kind.
    #[must_use]
    pub fn with(mut self, kind: LocationKind, location: Location) -> Self {
        self.locations[kind as usize] = Some(location);
        self
    }

    /// Adds the tracking area of the UE: its PLMN and its TAC.
    #[must_use]
    pub fn with_tai(self, plmn: impl Into<PlmnId>, tac: u16) -> Self {
        self.with(LocationKind::Tai, Location::new(plmn, tac.into()))
    }

    /// Adds the E-UTRAN cell of the UE: its PLMN and its ECI, of 28 bits.
    #[must_use]
    pub fn with_ecgi(self, plmn: impl Into<PlmnId>, eci: u32) -> Self {
        self.with(LocationKind::Ecgi, Location::new(plmn, eci))
    }

    /// Whether each location fits its fields.
    fn fits(&self) -> Result<(), Error> {
        for (at, (location, (name, _, _, second, _))) in
            self.locations.iter().zip(KINDS).enumerate()
        {
            let Some(location) = location else { continue };
            if location.smenb && at != EXTENDED {
                return Err(Error::Inconsistent {
                    ie: "User Location Information (ULI)",
                    field: "SMeNB",
                    clause: "8.21.8",
                });
            }
            let (bits, spare_bits) = widths(at, location.smenb);
            let most_second = match second {
                Some(_) if at == RAI => 0xff,
                Some(_) => u16::MAX,
                None => 0,
            };
            if location.code >> bits != 0
                || u32::from(location.spare) >> spare_bits != 0
                || location.second > most_second
            {
                return Err(Error::FieldLength {
                    ie: "User Location Information (ULI)",
                    field: name,
                });
            }
        }
        Ok(())
    }
}

impl<'a> Codec<'a> for Uli {
    type P = crate::Gtpv2c;

    fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(
        octets: &'i [u8],
    ) -> Option<Self> {
        let (&flags, mut rest) = octets.split_first()?;
        let mut value = Self::default();
        for (at, (_, size, _, second, _)) in KINDS.iter().enumerate() {
            if flags >> at & 1 == 0 {
                continue;
            }
            let (identity, after) = rest.split_at_checked(3 + size)?;
            rest = after;
            let plmn = PlmnId([identity[0], identity[1], identity[2]]);
            let codes = &identity[3..];
            let mut location = Location {
                plmn,
                ..Location::default()
            };
            let first = match second {
                Some(_) => {
                    location.second = u16::from_be_bytes([codes[2], codes[3]]);
                    &codes[..2]
                }
                None => codes,
            };
            let number = first
                .iter()
                .fold(0u32, |n, octet| n << 8 | u32::from(*octet));
            location.smenb = at == EXTENDED && codes[0] & 0x80 != 0;
            let (bits, spare_bits) = widths(at, location.smenb);
            location.code = number & ((1u32 << bits) - 1);
            location.spare = ((number >> bits) & ((1u32 << spare_bits) - 1)) as u8;
            if at == RAI {
                location.second = codes[2].into();
                location.spare = !codes[3];
            }
            value.locations[at] = Some(location);
        }
        value.extra = Extra::from(rest);
        Some(value)
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        self.fits()?;
        let flags = self
            .locations
            .iter()
            .enumerate()
            .fold(0u8, |flags, (at, l)| flags | u8::from(l.is_some()) << at);
        out.push(flags);
        for (at, (location, (_, size, _, second, _))) in
            self.locations.iter().zip(KINDS).enumerate()
        {
            let Some(location) = location else { continue };
            let octets = if second.is_some() { 2 } else { size };
            // The spare of an RAI is octet c+6, after its RAC
            let spare = if at == RAI { 0 } else { location.spare };
            out.extend_from_slice(&location.plmn.0);
            let (bits, _) = widths(at, location.smenb);
            let number = u32::from(location.smenb) << 23 | u32::from(spare) << bits | location.code;
            out.extend_from_slice(&number.to_be_bytes()[4 - octets..]);
            if at == RAI {
                out.extend_from_slice(&[location.second as u8, !location.spare]);
            } else if second.is_some() {
                out.extend_from_slice(&location.second.to_be_bytes());
            }
        }
        out.extend_from_slice(&self.extra);
        Ok(())
    }

    fn encoded_len(&self) -> usize {
        let identities = self
            .locations
            .iter()
            .zip(KINDS)
            .filter(|(l, _)| l.is_some());
        1 + identities.map(|(_, kind)| 3 + kind.1).sum::<usize>() + self.extra.len()
    }

    fn check(&self, path: &Path<'_>, found: &mut Vec<Deviation>) {
        let set = self
            .locations
            .iter()
            .enumerate()
            .any(|(at, l)| at != RAI && l.is_some_and(|location| location.spare != 0));
        if set {
            found.push(Deviation::new(path, "8.21", DeviationKind::SpareBits));
        }
        refused(path, "8.21", self.fits(), found);
        let both = self.get(LocationKind::MacroEnodeB).is_some()
            && self.get(LocationKind::ExtendedMacroEnodeB).is_some();
        if both {
            let rule = "unexpected Macro eNodeB ID: the ULI has an Extended Macro eNodeB ID too";
            found.push(Deviation::new(path, "8.21", DeviationKind::Rule(rule)));
        }
        if self.locations[RAI].is_some_and(|rai| rai.spare != 0) {
            let rule = DeviationKind::Rule("invalid RAI: the bits of its last octet are not all 1");
            found.push(Deviation::new(path, "8.21.3", rule));
        }
    }
}

impl Uli {
    /// The names of its fields in its tree.
    pub(crate) const FIELDS: &'static [&'static str] = &[
        "CGI",
        "SAI",
        "RAI",
        "TAI",
        "ECGI",
        "LAI",
        "Macro eNodeB ID",
        "Extended Macro eNodeB ID",
        "unknown octets",
    ];
    /// The members of its tree.
    pub(crate) const MEMBERS: &'static [&'static str] = Self::FIELDS;
    /// What its tree takes.
    #[cfg(feature = "tree")]
    pub(crate) const TAKES: &'static oxirush_utils::tree::Takes =
        &oxirush_utils::tree::Takes::Members(None, &[]);
    /// Not compared with the specification by `tests/spec.rs`.
    #[doc(hidden)]
    #[cfg(feature = "spec")]
    pub const LAYOUT: Option<&'static oxirush_utils::fields::Layout> = None;
}

/// `{"TAI": {"PLMN": "208-93", "TAC": 1}, "ECGI": {"PLMN": "208-93", "ECI": 257}}`. The
/// `Spare` of an RAI is its last octet, if it is not all 1's.
#[cfg(feature = "tree")]
mod tree_form {
    use oxirush_utils::fields::FieldTree;
    use oxirush_utils::tree::{self, Members, Reading, Refused, Tree, Value};

    use super::*;

    const MEMBERS: [&[&str]; 8] = [
        &["PLMN", "LAC", "CI", "Spare"],
        &["PLMN", "LAC", "SAC", "Spare"],
        &["PLMN", "LAC", "RAC", "Spare"],
        &["PLMN", "TAC", "Spare"],
        &["PLMN", "ECI", "Spare"],
        &["PLMN", "LAC", "Spare"],
        &["PLMN", "Macro eNodeB ID", "Spare"],
        &["PLMN", "SMeNB", "Extended Macro eNodeB ID", "Spare"],
    ];

    impl Tree for Uli {
        const NAME: &'static str = "User Location Information (ULI)";

        fn to_tree(&self) -> Value {
            let mut m = Members::new();
            for (at, (location, (name, _, code, second, _))) in
                self.locations.iter().zip(KINDS).enumerate()
            {
                let Some(location) = location else { continue };
                let mut e = Members::new();
                e.put("PLMN", location.plmn.to_tree());
                if location.smenb {
                    e.put("SMeNB", Value::Bool(true));
                }
                e.put(code, tree::unsigned(location.code.into()));
                if let Some(second) = second {
                    e.put(second, tree::unsigned(location.second.into()));
                }
                // Octet c+6 of an RAI as written, where it is not all 1's
                let (set, spare) = match at {
                    RAI => (location.spare != 0, !location.spare),
                    _ => (location.spare != 0, location.spare),
                };
                if set {
                    e.put("Spare", tree::unsigned(spare.into()));
                }
                m.put(name, e.finish());
            }
            if !self.extra.is_empty() {
                m.put("unknown octets", tree::octets(&self.extra));
            }
            m.finish()
        }

        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            let read = reading.members(value, Self::FIELDS)?;
            let mut uli = Self::default();
            for (at, (name, _, code, second, _)) in KINDS.into_iter().enumerate() {
                uli.locations[at] = reading.optional(&read, name, |v, r| {
                    let e = r.members(v, MEMBERS[at])?;
                    let plmn = r.member(&e, "PLMN", PlmnId::from_tree)?;
                    let smenb = at == EXTENDED
                        && r.optional(&e, "SMeNB", |v, r| r.boolean(v))?
                            .unwrap_or(false);
                    let (bits, spare_bits) = widths(at, smenb);
                    let code =
                        r.member(&e, code, |v, r| r.unsigned(v, 0, (1u64 << bits) - 1))? as u32;
                    let upper = if at == RAI { 0xff } else { 0xffff };
                    let second = match second {
                        Some(name) => r.member(&e, name, |v, r| r.unsigned(v, 0, upper))? as u16,
                        None => 0,
                    };
                    let written = r
                        .optional(&e, "Spare", |v, r| {
                            r.unsigned(v, 0, (1u64 << spare_bits) - 1)
                        })?
                        .map(|spare| spare as u8);
                    // Octet c+6 of an RAI, as written
                    let spare = match at {
                        RAI => !written.unwrap_or(0xff),
                        _ => written.unwrap_or(0),
                    };
                    Ok(Location {
                        plmn,
                        code,
                        second,
                        smenb,
                        spare,
                    })
                })?;
            }
            uli.extra = reading
                .optional(&read, "unknown octets", |v, r| r.octets(v))?
                .unwrap_or_default()
                .into();
            Ok(uli)
        }
    }
}
