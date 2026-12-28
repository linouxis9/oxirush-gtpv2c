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

//! Values that need code of their own: Cause (§8.4), PAA (§8.14) and FQ-CSID (§8.62).

use alloc::vec::Vec;
use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::Error;
use crate::check::{Deviation, DeviationKind, Path, refused};
use crate::enums::{CauseValue, PdnTypeValue};
use crate::ie::Codec;
use oxirush_utils::fields::{Extra, Read};
use oxirush_utils::identity::{self, Plmn};

/// The IE that a [`Cause`] is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OffendingIe {
    /// The IE type.
    pub ie_type: u8,
    /// The Length, which is 0.
    pub length: u16,
    /// The instance.
    pub instance: u8,
    /// The spare bits beside the instance.
    pub spare: u8,
}

impl OffendingIe {
    /// Creates the offending IE from its type and its instance.
    pub const fn new(ie_type: u8, instance: u8) -> Self {
        Self {
            ie_type,
            length: 0,
            instance,
            spare: 0,
        }
    }
}

/// Cause (§8.4): whether a request was accepted, or why it was rejected.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cause {
    /// The value.
    pub value: CauseValue,
    /// PCE: the error is about the PDN connection.
    pub pce: bool,
    /// BCE: the error is about the bearer context.
    pub bce: bool,
    /// CS: the error comes from the remote node.
    pub cs: bool,
    /// The spare bits of octet 6.
    pub spare: u8,
    /// The IE that is wrong or missing.
    pub offending_ie: Option<OffendingIe>,
    /// Octets of a later release.
    pub extra: Extra,
}

impl Cause {
    /// Creates a Cause from its value.
    pub fn new(value: CauseValue) -> Self {
        Self {
            value,
            ..Self::default()
        }
    }

    /// Adds the IE that is wrong or missing.
    #[must_use]
    pub fn with_offending_ie(mut self, ie: OffendingIe) -> Self {
        self.offending_ie = Some(ie);
        self
    }
}

impl From<CauseValue> for Cause {
    fn from(value: CauseValue) -> Self {
        Self::new(value)
    }
}

impl<'a> Codec<'a> for Cause {
    type P = crate::Gtpv2c;

    fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(
        octets: &'i [u8],
    ) -> Option<Self> {
        let [value, flags, rest @ ..] = octets else {
            return None;
        };
        let mut cause = Self {
            value: CauseValue::from_value(*value),
            pce: flags & 0x04 != 0,
            bce: flags & 0x02 != 0,
            cs: flags & 0x01 != 0,
            spare: flags >> 3,
            ..Self::default()
        };
        let rest = match rest {
            [ie_type, l0, l1, instance, after @ ..] => {
                cause.offending_ie = Some(OffendingIe {
                    ie_type: *ie_type,
                    length: u16::from_be_bytes([*l0, *l1]),
                    instance: instance & 0x0f,
                    spare: instance >> 4,
                });
                after
            }
            rest => rest,
        };
        cause.extra = Extra::from(rest);
        Some(cause)
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let too_large = |field| Error::FieldLength { ie: "Cause", field };
        if self.spare > 0x1f {
            return Err(too_large("Spare"));
        }
        if let Some(ie) = self.offending_ie
            && (ie.instance > 0x0f || ie.spare > 0x0f)
        {
            return Err(too_large("the instance of the offending IE"));
        }
        // Four or more extra octets would decode as an offending IE.
        if self.offending_ie.is_none() && self.extra.len() >= 4 {
            return Err(Error::Inconsistent {
                ie: "Cause",
                field: "the octets of a later release",
                clause: "8.4",
            });
        }
        out.push(self.value.value());
        out.push(
            self.spare << 3 | u8::from(self.pce) << 2 | u8::from(self.bce) << 1 | u8::from(self.cs),
        );
        if let Some(ie) = &self.offending_ie {
            out.push(ie.ie_type);
            out.extend_from_slice(&ie.length.to_be_bytes());
            out.push(ie.spare << 4 | ie.instance);
        }
        out.extend_from_slice(&self.extra);
        Ok(())
    }

    fn encoded_len(&self) -> usize {
        2 + 4 * usize::from(self.offending_ie.is_some()) + self.extra.len()
    }

    fn check(&self, path: &Path<'_>, found: &mut Vec<Deviation>) {
        oxirush_utils::fields::Field::check(&self.value, path, "8.4", found);
        let spare = self.spare != 0 || self.offending_ie.is_some_and(|ie| ie.spare != 0);
        if spare {
            found.push(Deviation::new(path, "8.4", DeviationKind::SpareBits));
        }
        if self.offending_ie.is_some_and(|ie| ie.length != 0) {
            found.push(Deviation::new(
                path,
                "8.4",
                DeviationKind::Rule("invalid offending IE: expected a Length of 0"),
            ));
        }
        // "Mandatory IE incorrect", "Mandatory IE missing" and "Conditional IE missing" come
        // with the IE. "Invalid length" can be about the message (§7.7.3)
        if matches!(self.value.value(), 69 | 70 | 103) && self.offending_ie.is_none() {
            found.push(Deviation::new(
                path,
                "8.4",
                DeviationKind::Rule("missing offending IE: this Cause names the IE that is wrong"),
            ));
        }
        // A Cause has 2 or 6 octets (§8.4).
        if !self.extra.is_empty() {
            found.push(Deviation::new(
                path,
                "8.4",
                DeviationKind::Rule("invalid length: expected 2 or 6 octets"),
            ));
        }
    }
}

/// PDN Address Allocation (PAA) carries the addresses of the UE (§8.14).
///
/// In a Create Session Request, an unspecified address such as `Ipv6Addr::UNSPECIFIED`
/// asks for a dynamic one (Table 7.2.1-1).
/// The [PDN Type](crate::PdnType) IE, when present, must match `pdn_type`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paa {
    /// The type, which says which addresses are present.
    pub pdn_type: PdnTypeValue,
    /// The spare bits of octet 5.
    pub spare: u8,
    /// The length of the IPv6 prefix, and the IPv6 prefix with the interface identifier. For
    /// IPv6 and IPv4v6.
    pub ipv6: Option<(u8, Ipv6Addr)>,
    /// The IPv4 address. For IPv4 and IPv4v6.
    pub ipv4: Option<Ipv4Addr>,
    /// The octets that follow.
    pub extra: Extra,
}

/// The length of an assigned prefix, or that of a request for a dynamic one.
fn prefix_length(address: Ipv6Addr) -> u8 {
    if address.is_unspecified() { 0 } else { 64 }
}

impl Paa {
    /// Creates the PAA of a UE with an IPv4 address.
    pub fn ipv4(address: Ipv4Addr) -> Self {
        Self {
            pdn_type: PdnTypeValue::Ipv4,
            ipv4: Some(address),
            ..Self::default()
        }
    }

    /// Creates the PAA of a UE with an IPv6 prefix.
    ///
    /// The IPv6 Prefix Length is 64 (§8.14), or 0 if the address is unspecified.
    pub fn ipv6(address: Ipv6Addr) -> Self {
        Self {
            pdn_type: PdnTypeValue::Ipv6,
            ipv6: Some((prefix_length(address), address)),
            ..Self::default()
        }
    }

    /// Creates the PAA of a UE with an IPv4 address and an IPv6 prefix.
    ///
    /// The IPv6 Prefix Length is the one of [`ipv6`](Self::ipv6).
    pub fn dual(ipv4: Ipv4Addr, ipv6: Ipv6Addr) -> Self {
        Self {
            pdn_type: PdnTypeValue::Ipv4v6,
            ipv4: Some(ipv4),
            ipv6: Some((prefix_length(ipv6), ipv6)),
            ..Self::default()
        }
    }

    /// Whether the value fits its fields, and the addresses are those of the PDN Type.
    fn fits(&self) -> Result<(), Error> {
        const IE: &str = "PDN Address Allocation (PAA)";
        let pdn_type = self.pdn_type.value();
        let too_large = |field| Err(Error::FieldLength { ie: IE, field });
        match () {
            _ if pdn_type > 7 => too_large("PDN Type"),
            _ if self.spare > 0x1f => too_large("Spare"),
            _ if self.ipv6.is_some() != matches!(pdn_type, 2 | 3)
                || self.ipv4.is_some() != matches!(pdn_type, 1 | 3) =>
            {
                Err(Error::Inconsistent {
                    ie: IE,
                    field: "PDN Address and Prefix",
                    clause: "8.14",
                })
            }
            _ => Ok(()),
        }
    }
}

impl<'a> Codec<'a> for Paa {
    type P = crate::Gtpv2c;

    fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(
        octets: &'i [u8],
    ) -> Option<Self> {
        let (&first, mut rest) = octets.split_first()?;
        let mut paa = Self {
            pdn_type: PdnTypeValue::from_value(first & 0x07),
            spare: first >> 3,
            ..Self::default()
        };
        if matches!(paa.pdn_type.value(), 2 | 3) {
            let (&length, after) = rest.split_first()?;
            let address: [u8; 16] = after.get(..16)?.try_into().ok()?;
            paa.ipv6 = Some((length, Ipv6Addr::from(address)));
            rest = &after[16..];
        }
        if matches!(paa.pdn_type.value(), 1 | 3) {
            let address: [u8; 4] = rest.get(..4)?.try_into().ok()?;
            paa.ipv4 = Some(Ipv4Addr::from(address));
            rest = &rest[4..];
        }
        paa.extra = Extra::from(rest);
        Some(paa)
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        self.fits()?;
        out.push(self.spare << 3 | self.pdn_type.value());
        if let Some((length, address)) = &self.ipv6 {
            out.push(*length);
            out.extend_from_slice(&address.octets());
        }
        if let Some(address) = &self.ipv4 {
            out.extend_from_slice(&address.octets());
        }
        out.extend_from_slice(&self.extra);
        Ok(())
    }

    fn encoded_len(&self) -> usize {
        1 + self.ipv6.map_or(0, |_| 17) + self.ipv4.map_or(0, |_| 4) + self.extra.len()
    }

    fn check(&self, path: &Path<'_>, found: &mut Vec<Deviation>) {
        if self.spare != 0 {
            found.push(Deviation::new(path, "8.14", DeviationKind::SpareBits));
        }
        refused(path, "8.14", self.fits(), found);
        // A dynamic request has an all-zero IPv6 field (Table 7.2.1-1).
        if let Some((length, address)) = self.ipv6
            && length != 64
            && !(length == 0 && address.is_unspecified())
        {
            let rule = "invalid IPv6 prefix length: expected 64 or an all-zero request";
            found.push(Deviation::new(path, "8.14", DeviationKind::Rule(rule)));
        }
        if matches!(self.pdn_type, PdnTypeValue::NonIp | PdnTypeValue::Ethernet)
            && !self.extra.is_empty()
        {
            let rule = "unexpected address octets for Non-IP or Ethernet";
            found.push(Deviation::new(path, "8.14", DeviationKind::Rule(rule)));
        }
        if matches!(self.pdn_type.value(), 0 | 6 | 7) {
            found.push(Deviation::new(
                path,
                "8.14",
                DeviationKind::ReservedValue {
                    value: self.pdn_type.value().into(),
                },
            ));
        }
    }

    fn check_placed(&self, table: &'static str, path: &Path<'_>, found: &mut Vec<Deviation>) {
        let Some((length, address)) = self.ipv6 else {
            return;
        };
        let rule = match table {
            "Table 7.2.1-1" if length != 0 && address.is_unspecified() => {
                "expected an IPv6 Prefix Length of 0 in the request for a dynamic address"
            }
            "Table 7.2.2-1" if address.octets()[8..] == [0; 8] => {
                "expected a nonzero IPv6 interface identifier in the assigned address"
            }
            _ => return,
        };
        found.push(Deviation::new(path, table, DeviationKind::Rule(rule)));
    }
}

/// The node of an [`FqCsid`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeId {
    /// An IPv4 address.
    Ipv4(Ipv4Addr),
    /// An IPv6 address.
    Ipv6(Ipv6Addr),
    /// The PLMN as MCC × 1000 + MNC in the high 20 bits, and a number in the low 12 bits.
    Plmn(u32),
}

impl Default for NodeId {
    fn default() -> Self {
        Self::Ipv4(Ipv4Addr::UNSPECIFIED)
    }
}

/// FQ-CSID (§8.62): a node and its PDN connection sets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FqCsid {
    /// The node.
    pub node_id: NodeId,
    /// The identifiers of the connection sets, at most 15.
    pub csids: Vec<u16>,
    /// Octets of a later release.
    pub extra: Extra,
}

impl FqCsid {
    /// The number of connection sets, which has 4 bits.
    fn count(&self) -> Result<u8, Error> {
        let count = u8::try_from(self.csids.len()).ok();
        let count = count.filter(|count| *count < 16);
        count.ok_or(Error::FieldLength {
            ie: "FQ-CSID",
            field: "Number of CSIDs",
        })
    }
}

impl<'a> Codec<'a> for FqCsid {
    type P = crate::Gtpv2c;

    fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(
        octets: &'i [u8],
    ) -> Option<Self> {
        let (&first, rest) = octets.split_first()?;
        let (kind, count) = (first >> 4, usize::from(first & 0x0f));
        let (node_id, rest) = match kind {
            0 => (
                NodeId::Ipv4(Ipv4Addr::from(<[u8; 4]>::try_from(rest.get(..4)?).ok()?)),
                &rest[4..],
            ),
            1 => (
                NodeId::Ipv6(Ipv6Addr::from(<[u8; 16]>::try_from(rest.get(..16)?).ok()?)),
                &rest[16..],
            ),
            2 => (
                NodeId::Plmn(u32::from_be_bytes(rest.get(..4)?.try_into().ok()?)),
                &rest[4..],
            ),
            _ => return None,
        };
        let csids = rest.get(..2 * count)?;
        Some(Self {
            node_id,
            csids: csids
                .chunks(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect(),
            extra: Extra::from(&rest[2 * count..]),
        })
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let count = self.count()?;
        let kind = match self.node_id {
            NodeId::Ipv4(_) => 0,
            NodeId::Ipv6(_) => 1,
            NodeId::Plmn(_) => 2,
        };
        out.push(kind << 4 | count);
        match self.node_id {
            NodeId::Ipv4(address) => out.extend_from_slice(&address.octets()),
            NodeId::Ipv6(address) => out.extend_from_slice(&address.octets()),
            NodeId::Plmn(number) => out.extend_from_slice(&number.to_be_bytes()),
        }
        for csid in &self.csids {
            out.extend_from_slice(&csid.to_be_bytes());
        }
        out.extend_from_slice(&self.extra);
        Ok(())
    }

    fn encoded_len(&self) -> usize {
        let node = match self.node_id {
            NodeId::Ipv6(_) => 16,
            _ => 4,
        };
        1 + node + 2 * self.csids.len() + self.extra.len()
    }

    fn check(&self, path: &Path<'_>, found: &mut Vec<Deviation>) {
        refused(path, "8.62", self.count().map(|_| ()), found);
    }
}

/// IP Address (§8.9): an IPv4 or an IPv6 address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IpAddress(pub IpAddr);

impl IpAddress {
    /// Creates the IE from its address.
    pub fn new(address: impl Into<IpAddr>) -> Self {
        Self(address.into())
    }
}

impl From<IpAddr> for IpAddress {
    fn from(address: IpAddr) -> Self {
        Self(address)
    }
}

impl From<Ipv4Addr> for IpAddress {
    fn from(address: Ipv4Addr) -> Self {
        Self(address.into())
    }
}

impl From<Ipv6Addr> for IpAddress {
    fn from(address: Ipv6Addr) -> Self {
        Self(address.into())
    }
}

impl Read for IpAddress {
    type Value<'r> = IpAddr;
    #[inline]
    fn read(&self) -> IpAddr {
        self.0
    }
}

impl<'a> Codec<'a> for IpAddress {
    type P = crate::Gtpv2c;

    fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(
        octets: &'i [u8],
    ) -> Option<Self> {
        if let Ok(address) = <[u8; 4]>::try_from(octets) {
            return Some(Self(address.into()));
        }
        <[u8; 16]>::try_from(octets)
            .ok()
            .map(|address| Self(address.into()))
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        match self.0 {
            IpAddr::V4(address) => out.extend_from_slice(&address.octets()),
            IpAddr::V6(address) => out.extend_from_slice(&address.octets()),
        }
        Ok(())
    }

    fn encoded_len(&self) -> usize {
        match self.0 {
            IpAddr::V4(_) => 4,
            IpAddr::V6(_) => 16,
        }
    }
}

/// PLMN ID (§8.50): a PLMN, in the encoding of TS 36.413.
///
/// It is not the encoding of [`Plmn`](crate::Plmn), which the other IEs have: the digits of an
/// MNC of 3 digits have other places.
///
/// ```
/// use oxirush_gtpv2c::{Plmn, PlmnId};
///
/// assert_eq!(PlmnId::new("310", "410")?, PlmnId([0x13, 0x40, 0x01]));
/// assert_eq!(Plmn::new("310", "410")?, Plmn([0x13, 0x00, 0x14]));
/// # Ok::<(), oxirush_gtpv2c::identity::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlmnId(pub [u8; 3]);

impl PlmnId {
    /// Creates a PLMN from its MCC and its MNC, such as `"208"` and `"93"`.
    ///
    /// # Errors
    ///
    /// The MCC is not 3 digits, or the MNC is not 2 or 3 digits.
    pub fn new(mcc: &str, mnc: &str) -> Result<Self, identity::Error> {
        Plmn::new(mcc, mnc).map(Self::from)
    }

    /// Returns the PLMN, or `None` if a digit is invalid.
    pub fn plmn(self) -> Option<Plmn> {
        Plmn::from_ap_octets(self.0).ok()
    }
}

impl From<Plmn> for PlmnId {
    fn from(plmn: Plmn) -> Self {
        Self(plmn.to_ap_octets())
    }
}

impl<'a> Codec<'a> for PlmnId {
    type P = crate::Gtpv2c;

    fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(
        octets: &'i [u8],
    ) -> Option<Self> {
        octets.try_into().ok().map(Self)
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        out.extend_from_slice(&self.0);
        Ok(())
    }

    fn encoded_len(&self) -> usize {
        3
    }
}

/// Integer Number (§8.118): a number of 1, 2 or 4 octets.
///
/// | IE | Octets |
/// |----|--------|
/// | UE Usage Type | 1 |
/// | DL Buffering Suggested Packet Count | 1 or 2 |
/// | Maximum Wait Time, DL Data Packets Size | 2 |
/// | Remaining Running Service Gap Timer | 4 |
///
/// A `u8`, a `u16` and a `u32` convert into a number of their size:
///
/// ```
/// use oxirush_gtpv2c::{ContextResponse, IntegerNumber};
///
/// let response = ContextResponse::default().with_ue_usage_type(7u8);
/// assert_eq!(response.ue_usage_type()?, &IntegerNumber { value: 7, size: 1 });
/// # Ok::<(), oxirush_gtpv2c::Error>(())
/// ```
///
/// A UE Usage Type of 0 octets says that the subscriber has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IntegerNumber {
    /// The number. 0 if there are no octets.
    pub value: u32,
    /// The number of octets, 0 to 4.
    pub size: u8,
}

impl From<u8> for IntegerNumber {
    fn from(value: u8) -> Self {
        let value = value.into();
        Self { value, size: 1 }
    }
}

impl From<u16> for IntegerNumber {
    fn from(value: u16) -> Self {
        let value = value.into();
        Self { value, size: 2 }
    }
}

impl From<u32> for IntegerNumber {
    fn from(value: u32) -> Self {
        Self { value, size: 4 }
    }
}

/// The numbers of octets of each Integer Number, by the name of its row (§8.118).
const SIZES: [(&str, &[u8], &str); 5] = [
    ("UE Usage Type", &[0, 1], "invalid size: expected 1 octet"),
    (
        "DL Buffering Suggested Packet Count",
        &[1, 2],
        "invalid size: expected 1 or 2 octets",
    ),
    ("Maximum Wait Time", &[2], "invalid size: expected 2 octets"),
    (
        "DL Data Packets Size",
        &[2],
        "invalid size: expected 2 octets",
    ),
    (
        "Remaining Running Service Gap Timer",
        &[4],
        "invalid size: expected 4 octets",
    ),
];

impl IntegerNumber {
    /// Whether the number fits its octets.
    fn fits(&self) -> Result<(), Error> {
        let most = [0, 0xff, 0xffff, 0xff_ffff, u32::MAX];
        let most = most.get(usize::from(self.size));
        match most.is_some_and(|most| self.value <= *most) {
            true => Ok(()),
            false => Err(Error::FieldLength {
                ie: "Integer Number",
                field: "Integer Number Value",
            }),
        }
    }
}

impl<'a> Codec<'a> for IntegerNumber {
    type P = crate::Gtpv2c;

    fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(
        octets: &'i [u8],
    ) -> Option<Self> {
        let size = u8::try_from(octets.len()).ok().filter(|size| *size <= 4)?;
        let value = octets
            .iter()
            .fold(0, |value, octet| value << 8 | u32::from(*octet));
        Some(Self { value, size })
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        self.fits()?;
        out.extend_from_slice(&self.value.to_be_bytes()[4 - usize::from(self.size)..]);
        Ok(())
    }

    fn encoded_len(&self) -> usize {
        self.size.into()
    }

    fn check(&self, path: &Path<'_>, found: &mut Vec<Deviation>) {
        refused(path, "8.118", self.fits(), found);
        let Path::Row { row, .. } = path else { return };
        let sizes = SIZES.iter().find(|(name, ..)| name == row);
        if let Some((_, expected, rule)) = sizes
            && !expected.contains(&self.size)
        {
            found.push(Deviation::new(path, "8.118", DeviationKind::Rule(rule)));
        }
    }
}

macro_rules! consts {
    ($($ty:ident [$($name:literal),*];)*) => {$(
        impl $ty {
            /// The names of its fields in its tree.
            pub(crate) const FIELDS: &'static [&'static str] = &[$($name),*];
            /// The members of its tree.
            pub(crate) const MEMBERS: &'static [&'static str] = Self::FIELDS;
            /// What its tree takes.
            #[cfg(feature = "tree")]
            pub(crate) const TAKES: &'static oxirush_utils::tree::Takes = &oxirush_utils::tree::Takes::Members(None, &[]);
            /// Not compared with the specification by `tests/spec.rs`.
            #[doc(hidden)]
            #[cfg(feature = "spec")]
            pub const LAYOUT: Option<&'static oxirush_utils::fields::Layout> = None;
        }
    )*};
}

/// The items of an IE whose tree is text.
macro_rules! text_consts {
    ($($ty:ident $takes:expr;)*) => {$(
        impl $ty {
            /// Its tree is text, which stands for no field.
            pub(crate) const FIELDS: &'static [&'static str] = &[];
            /// The members of its tree.
            pub(crate) const MEMBERS: &'static [&'static str] = &[];
            /// What its tree takes.
            #[cfg(feature = "tree")]
            pub(crate) const TAKES: &'static oxirush_utils::tree::Takes = {
                use oxirush_utils::tree::Takes;
                $takes
            };
            /// Not compared with the specification by `tests/spec.rs`.
            #[doc(hidden)]
            #[cfg(feature = "spec")]
            pub const LAYOUT: Option<&'static oxirush_utils::fields::Layout> = None;
        }
    )*};
}

text_consts! {
    IpAddress &Takes::OneOf(&[&Takes::Ipv4, &Takes::Ipv6]);
    PlmnId &Takes::OneOf(&[
        &Takes::Plmn,
        &Takes::Members(None, &[("PLMN ID", &Takes::Octets(Some(3)))]),
    ]);
}

consts! {
    IntegerNumber ["Integer Number Value", "length"];
    Cause ["Cause value", "PCE", "BCE", "CS", "Spare", "Offending IE", "unknown octets"];
    Paa ["PDN Type", "Spare", "IPv6 Prefix Length", "IPv6 address", "IPv4 address", "unknown octets"];
    FqCsid ["Node-ID", "PDN Connection Set Identifier (CSID)", "unknown octets"];
}

#[cfg(feature = "tree")]
mod tree_form {
    use oxirush_utils::fields::FieldTree;
    use oxirush_utils::tree::{self, Members, Reading, Refused, Tree, Value};

    use super::*;

    fn flag(m: &mut Members, name: &'static str, set: bool) {
        if set {
            m.put(name, Value::Bool(true));
        }
    }

    fn read_flag(
        read: &tree::Read<'_>,
        name: &'static str,
        reading: &mut Reading,
    ) -> Result<bool, Refused> {
        Ok(reading
            .optional(read, name, |v, r| r.boolean(v))?
            .unwrap_or(false))
    }

    fn extra(read: &tree::Read<'_>, reading: &mut Reading) -> Result<Extra, Refused> {
        Ok(reading
            .optional(read, "unknown octets", |v, r| r.octets(v))?
            .unwrap_or_default()
            .into())
    }

    /// `{"Cause value": "Mandatory IE missing", "Offending IE": {"Type": 82, "Instance": 0}}`.
    impl Tree for Cause {
        const NAME: &'static str = "Cause";
        fn to_tree(&self) -> Value {
            let mut m = Members::new();
            m.put("Cause value", self.value.to_tree());
            flag(&mut m, "PCE", self.pce);
            flag(&mut m, "BCE", self.bce);
            flag(&mut m, "CS", self.cs);
            if self.spare != 0 {
                m.put("Spare", tree::unsigned(self.spare.into()));
            }
            if let Some(ie) = &self.offending_ie {
                let mut e = Members::new();
                e.put("Type", tree::unsigned(ie.ie_type.into()));
                if ie.length != 0 {
                    e.put("Length", tree::unsigned(ie.length.into()));
                }
                e.put("Instance", tree::unsigned(ie.instance.into()));
                if ie.spare != 0 {
                    e.put("Spare", tree::unsigned(ie.spare.into()));
                }
                m.put("Offending IE", e.finish());
            }
            if !self.extra.is_empty() {
                m.put("unknown octets", tree::octets(&self.extra));
            }
            m.finish()
        }
        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            let read = reading.members(value, Self::FIELDS)?;
            Ok(Self {
                value: reading.member(&read, "Cause value", CauseValue::from_tree)?,
                pce: read_flag(&read, "PCE", reading)?,
                bce: read_flag(&read, "BCE", reading)?,
                cs: read_flag(&read, "CS", reading)?,
                spare: reading
                    .optional(&read, "Spare", |v, r| r.unsigned(v, 0, 0x1f))?
                    .unwrap_or(0) as u8,
                offending_ie: reading.optional(&read, "Offending IE", |v, r| {
                    let e = r.members(v, &["Type", "Length", "Instance", "Spare"])?;
                    let instance = r
                        .optional(&e, "Instance", |v, r| r.unsigned(v, 0, 15))?
                        .unwrap_or(0) as u8;
                    let spare = r
                        .optional(&e, "Spare", |v, r| r.unsigned(v, 0, 15))?
                        .unwrap_or(0) as u8;
                    Ok(OffendingIe {
                        ie_type: r.member(&e, "Type", |v, r| r.unsigned(v, 0, 255))? as u8,
                        length: r
                            .optional(&e, "Length", |v, r| r.unsigned(v, 0, 65535))?
                            .unwrap_or(0) as u16,
                        instance,
                        spare,
                    })
                })?,
                extra: extra(&read, reading)?,
            })
        }
    }

    fn address<T: core::str::FromStr>(
        v: &Value,
        r: &mut Reading,
        what: &str,
    ) -> Result<T, Refused> {
        v.as_str()
            .and_then(|text| text.parse().ok())
            .ok_or_else(|| r.mismatch(what, v))
    }

    /// `"10.0.0.1"`.
    impl Tree for IpAddress {
        const NAME: &'static str = "IP Address";
        fn to_tree(&self) -> Value {
            tree::text(alloc::format!("{}", self.0))
        }
        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            address(value, reading, "an IPv4 or IPv6 address").map(Self)
        }
    }

    /// `"208-93"`, or `{"PLMN ID": "0af839"}` for a digit that is invalid.
    impl Tree for PlmnId {
        const NAME: &'static str = "PLMN ID";
        fn to_tree(&self) -> Value {
            match self.plmn().filter(|plmn| Self::from(*plmn) == *self) {
                Some(plmn) => tree::text(alloc::format!("{plmn}")),
                None => tree::alternative("PLMN ID", tree::octets(&self.0)),
            }
        }
        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            if value.as_object().is_none() {
                return address::<Plmn>(value, reading, "a PLMN such as 208-93").map(Self::from);
            }
            let (_, octets) = reading.alternative(value, &["PLMN ID"])?;
            reading.within("PLMN ID", octets, |value, reading| {
                let octets = reading.octets(value)?;
                let octets = <[u8; 3]>::try_from(&octets[..]).ok();
                octets
                    .map(Self)
                    .ok_or_else(|| reading.mismatch("3 octets", value))
            })
        }
    }

    /// `{"Integer Number Value": 7, "length": 1}`.
    impl Tree for IntegerNumber {
        const NAME: &'static str = "Integer Number";
        fn to_tree(&self) -> Value {
            let mut m = Members::new();
            m.put("Integer Number Value", tree::unsigned(self.value.into()));
            m.put("length", tree::unsigned(self.size.into()));
            m.finish()
        }
        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            let read = reading.members(value, Self::FIELDS)?;
            let number = reading.member(&read, "Integer Number Value", |v, r| {
                r.unsigned(v, 0, u32::MAX.into())
            })?;
            let size = reading.member(&read, "length", |v, r| r.unsigned(v, 0, 4))?;
            Ok(Self {
                value: number as u32,
                size: size as u8,
            })
        }
    }

    /// `{"PDN Type": 3, "IPv6 Prefix Length": 64, "IPv6 address": "2001:db8::1", "IPv4 address": "10.45.0.2"}`.
    impl Tree for Paa {
        const NAME: &'static str = "PDN Address Allocation (PAA)";
        fn to_tree(&self) -> Value {
            let mut m = Members::new();
            m.put("PDN Type", self.pdn_type.to_tree());
            if self.spare != 0 {
                m.put("Spare", tree::unsigned(self.spare.into()));
            }
            if let Some((length, address)) = &self.ipv6 {
                m.put("IPv6 Prefix Length", tree::unsigned((*length).into()));
                m.put("IPv6 address", tree::text(alloc::format!("{address}")));
            }
            if let Some(address) = &self.ipv4 {
                m.put("IPv4 address", tree::text(alloc::format!("{address}")));
            }
            if !self.extra.is_empty() {
                m.put("unknown octets", tree::octets(&self.extra));
            }
            m.finish()
        }
        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            let read = reading.members(value, Self::FIELDS)?;
            let pdn_type = reading.member(&read, "PDN Type", PdnTypeValue::from_tree)?;
            let length =
                reading.optional(&read, "IPv6 Prefix Length", |v, r| r.unsigned(v, 0, 255))?;
            let ipv6 = reading.optional(&read, "IPv6 address", |v, r| {
                address::<Ipv6Addr>(v, r, "an IPv6 address")
            })?;
            Ok(Self {
                pdn_type,
                spare: reading
                    .optional(&read, "Spare", |v, r| r.unsigned(v, 0, 0x1f))?
                    .unwrap_or(0) as u8,
                ipv6: ipv6.map(|address| {
                    let length = length.map_or(prefix_length(address), |length| length as u8);
                    (length, address)
                }),
                ipv4: reading.optional(&read, "IPv4 address", |v, r| {
                    address::<Ipv4Addr>(v, r, "an IPv4 address")
                })?,
                extra: extra(&read, reading)?,
            })
        }
    }

    /// `{"Node-ID": "10.0.0.1", "PDN Connection Set Identifier (CSID)": [1, 2]}`, a Node-ID
    /// of type 2 as `{"MCC MNC and number": n}`.
    impl Tree for FqCsid {
        const NAME: &'static str = "FQ-CSID";
        fn to_tree(&self) -> Value {
            let mut m = Members::new();
            let node = match self.node_id {
                NodeId::Ipv4(address) => tree::text(alloc::format!("{address}")),
                NodeId::Ipv6(address) => tree::text(alloc::format!("{address}")),
                NodeId::Plmn(number) => {
                    tree::alternative("MCC MNC and number", tree::unsigned(number.into()))
                }
            };
            m.put("Node-ID", node);
            let csids = self.csids.iter().map(|csid| tree::unsigned((*csid).into()));
            m.put(
                "PDN Connection Set Identifier (CSID)",
                Value::Array(csids.collect()),
            );
            if !self.extra.is_empty() {
                m.put("unknown octets", tree::octets(&self.extra));
            }
            m.finish()
        }
        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            let read = reading.members(value, Self::FIELDS)?;
            let node_id = reading.member(&read, "Node-ID", |v, r| {
                if let Some(text) = v.as_str() {
                    if let Ok(address) = text.parse::<Ipv4Addr>() {
                        return Ok(NodeId::Ipv4(address));
                    }
                    if let Ok(address) = text.parse::<Ipv6Addr>() {
                        return Ok(NodeId::Ipv6(address));
                    }
                    return Err(r.mismatch("an address, or {\"MCC MNC and number\": n}", v));
                }
                let (_, content) = r.alternative(v, &["MCC MNC and number"])?;
                r.within("MCC MNC and number", content, |v, r| {
                    r.unsigned(v, 0, u32::MAX.into())
                })
                .map(|n| NodeId::Plmn(n as u32))
            })?;
            let csids = reading.member(&read, "PDN Connection Set Identifier (CSID)", |v, r| {
                r.list(v, |e, r| r.unsigned(e, 0, 65535).map(|csid| csid as u16))
            })?;
            Ok(Self {
                node_id,
                csids,
                extra: extra(&read, reading)?,
            })
        }
    }
}

oxirush_utils::owned_as_itself!(Cause, Paa, FqCsid, IntegerNumber, IpAddress, PlmnId, Uli);

use crate::mm_context::MmContextEpsSecurityContextQuadrupletsAndQuintuplets;
use crate::tft::{EpsBearerLevelTrafficFlowTemplate, Tad};
use crate::uli::Uli;
oxirush_utils::reads_itself!(
    Cause,
    Paa,
    FqCsid,
    IntegerNumber,
    PlmnId,
    Uli,
    EpsBearerLevelTrafficFlowTemplate<'a>,
    Tad<'a>,
    MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'a>,
);

#[cfg(test)]
mod tests {
    use super::SIZES;
    use alloc::collections::BTreeSet;

    /// `check()` finds the sizes of an Integer Number by the name of its row.
    #[test]
    fn each_integer_number_has_its_sizes() {
        let rows = (crate::table::MESSAGE_TYPES.iter())
            .flat_map(|info| info.table.rows)
            .filter(|row| row.key.0 == 187)
            .map(|row| row.name);
        let names = SIZES.iter().map(|(name, ..)| *name);
        assert_eq!(names.collect::<BTreeSet<_>>(), rows.collect());
    }
}
