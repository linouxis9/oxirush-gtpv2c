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

//! The values of the IEs of clause 8.

use core::net::{Ipv4Addr, Ipv6Addr};

use crate::Octets;
use crate::check::{Deviation, DeviationKind};
use crate::enums::{InterfaceType, PdnTypeValue, RatTypeValue, SelectionModeValue};
use crate::fields::{Rest, U24, U40};

/// Nine octets of a field.
type Octets9 = [u8; 9];
/// Twelve octets of a field.
type Octets12 = [u8; 12];
use crate::ie::Codec;
use crate::macros::gtpv2c_layout;
use oxirush_utils::fields::PlmnId as Plmn;

gtpv2c_layout! {
    /// Aggregate Maximum Bit Rate (AMBR) (§8.7): the bit rates of an APN, in kbps.
    pub struct Ambr "8.7" { fields { uplink "APN-AMBR for uplink": u32, downlink "APN-AMBR for downlink": u32 } }
    /// Bearer Level Quality of Service (Bearer QoS) (§8.15): the QCI, the ARP and the bit
    /// rates of a bearer. The bit rates are in kbps.
    pub struct BearerLevelQualityOfService "8.15" {
        flags(u8) { pci "PCI": 7, pl "PL": 3 / 4, pvi "PVI": 1 }
        qci "Label (QCI)": u8,
        mbr_uplink "Maximum bit rate for uplink": U40,
        mbr_downlink "Maximum bit rate for downlink": U40,
        gbr_uplink "Guaranteed bit rate for uplink": U40,
        gbr_downlink "Guaranteed bit rate for downlink": U40,
    }
    /// Serving Network (§8.18): the PLMN that serves the UE.
    pub struct ServingNetwork "8.18" { fields { value "PLMN": Plmn } }
    /// Fully Qualified TEID (F-TEID) (§8.22): one end of a tunnel, with its interface, its
    /// TEID and its addresses.
    pub struct FTeid "8.22" {
        flags(u8) { v4 "V4": 8, v6 "V6": 7, interface_type "Interface Type": 1 / 6 as InterfaceType }
        teid "TEID / GRE Key": u32,
        ipv4 "IPv4 address": Ipv4Addr if v4,
        ipv6 "IPv6 address": Ipv6Addr if v6,
    } check(this, path, found) {
        // One of fewer octets is too short (Table 8.1-1)
        if !this.v4 && !this.v6 && this.extra.len() >= 4 {
            let rule = DeviationKind::Rule("missing address: expected an IPv4 or IPv6 address");
            found.push(Deviation::new(path, "8.22", rule));
        }
    }
    /// Trace Information (§8.31): what to trace (TS 32.422), and the address that collects
    /// the trace.
    pub struct TraceInformation<'a> "8.31" {
        fields {
            plmn "PLMN": Plmn,
            trace_id "Trace ID": U24,
            triggering_events "Triggering Events": Octets9,
            ne_types "List of NE Types": u16,
            session_trace_depth "Session Trace Depth": u8,
            interfaces "List of Interfaces": Octets12,
            collection_entity "IP Address of Trace Collection Entity": Rest<'a>
        }
    }
}

crate::macros::gtpv2c_bits! {
    /// EPS Bearer ID (EBI) (§8.8).
    pub struct Ebi "8.8" octets 1 min 1 {
        value "EPS Bearer ID (EBI)": 0 1 4,
    }
}

crate::macros::gtpv2c_bits! {
    /// PDN Type (§8.34): IPv4, IPv6, IPv4v6, Non-IP or Ethernet.
    pub struct PdnType "8.34" octets 1 min 1 {
        value "PDN Type": 0 1 3 as PdnTypeValue,
    }
}

crate::macros::gtpv2c_bits! {
    /// Selection Mode (§8.58): who chose the APN.
    pub struct SelectionMode "8.58" octets 1 min 1 {
        value "Selection Mode": 0 1 2 as SelectionModeValue,
    }
}

/// A value of one field. Its tree is the field alone.
macro_rules! gtpv2c_field {
    ($( $(#[$meta:meta])* $ty:ident($t:ty) $field:literal $clause:literal; )*) => {$(
        gtpv2c_layout! {
            $(#[$meta])*
            pub struct $ty $clause read value: $t { fields { value $field: $t } }
        }

        impl $ty {
            /// Creates the IE from its value.
            pub fn new(value: $t) -> Self {
                Self { value, extra: crate::fields::Extra::EMPTY }
            }
        }

        impl From<$t> for $ty {
            fn from(value: $t) -> Self {
                Self::new(value)
            }
        }
    )*};
}

gtpv2c_field! {
    /// Recovery (§8.5): the Restart Counter of the sender, which changes at each restart.
    Recovery(u8) "Recovery (Restart Counter)" "8.5";
    /// RAT Type (§8.17): the radio access technology of the UE.
    RatType(RatTypeValue) "RAT Type" "8.17";
    /// Delay Value (§8.27): a delay, in units of 50 ms.
    DelayValue(u8) "Delay Value" "8.27";
    /// Charging ID (§8.29).
    ChargingId(u32) "Charging ID value" "8.29";
    /// Charging Characteristics (§8.30), defined in TS 32.251.
    ChargingCharacteristics(u16) "Charging Characteristics value" "8.30";
    /// Port Number (§8.56).
    PortNumber(u16) "Port Number" "8.56";
    /// APN Restriction (§8.57): a type of Table 8.57-1.
    ApnRestriction(u8) "Restriction Type value" "8.57";
    /// Node Type (§8.65): 0 for an MME, 1 for an SGSN.
    NodeType(u8) "Node Type" "8.65";
}

crate::macros::gtpv2c_bits! {
    /// Indication (§8.12): the flags of a message. A sender of an earlier release sends fewer
    /// octets.
    pub struct Indication "8.12" octets 10 min 1 {
        daf "DAF": 0 8 1,
        dtf "DTF": 0 7 1,
        hi "HI": 0 6 1,
        dfi "DFI": 0 5 1,
        oi "OI": 0 4 1,
        isrsi "ISRSI": 0 3 1,
        israi "ISRAI": 0 2 1,
        sgwci "SGWCI": 0 1 1,
        sqci "SQCI": 1 8 1,
        uimsi "UIMSI": 1 7 1,
        cfsi "CFSI": 1 6 1,
        crsi "CRSI": 1 5 1,
        p "P": 1 4 1,
        pt "PT": 1 3 1,
        si "SI": 1 2 1,
        msv "MSV": 1 1 1,
        retloc "RetLoc": 2 8 1,
        pbic "PBIC": 2 7 1,
        srni "SRNI": 2 6 1,
        s6af "S6AF": 2 5 1,
        s4af "S4AF": 2 4 1,
        mbmdt "MBMDT": 2 3 1,
        israu "ISRAU": 2 2 1,
        ccrsi "CCRSI": 2 1 1,
        cprai "CPRAI": 3 8 1,
        arrl "ARRL": 3 7 1,
        ppof "PPOF": 3 6 1,
        ppon_ppei "PPON/PPEI": 3 5 1,
        ppsi "PPSI": 3 4 1,
        csfbi "CSFBI": 3 3 1,
        clii "CLII": 3 2 1,
        cpsr "CPSR": 3 1 1,
        nsi "NSI": 4 8 1,
        uasi "UASI": 4 7 1,
        dtci "DTCI": 4 6 1,
        bdwi "BDWI": 4 5 1,
        psci "PSCI": 4 4 1,
        pcri "PCRI": 4 3 1,
        aosi "AOSI": 4 2 1,
        aopi "AOPI": 4 1 1,
        roaai "ROAAI": 5 8 1,
        epcosi "EPCOSI": 5 7 1,
        cpopci "CPOPCI": 5 6 1,
        pmtsmi "PMTSMI": 5 5 1,
        s11tf "S11TF": 5 4 1,
        pnsi "PNSI": 5 3 1,
        unaccsi "UNACCSI": 5 2 1,
        wpmsi "WPMSI": 5 1 1,
        n5gsnn26 "5GSNN26": 6 8 1,
        reprefi "REPREFI": 6 7 1,
        n5gsiwk "5GSIWK": 6 6 1,
        eevrsi "EEVRSI": 6 5 1,
        ltemui "LTEMUI": 6 4 1,
        ltempi "LTEMPI": 6 3 1,
        enbcrsi "ENBCRSI": 6 2 1,
        tspcmi "TSPCMI": 6 1 1,
        csrmfi "CSRMFI": 7 8 1,
        mtedtn "MTEDTN": 7 7 1,
        mtedta "MTEDTA": 7 6 1,
        n5gnmi "N5GNMI": 7 5 1,
        n5gcnrs "5GCNRS": 7 4 1,
        n5gcnri "5GCNRI": 7 3 1,
        n5srhoi "5SRHOI": 7 2 1,
        ethpdn "ETHPDN": 7 1 1,
        nspusi "NSPUSI": 8 8 1,
        pgwrnsi "PGWRNSI": 8 7 1,
        rppcsi "RPPCSI": 8 6 1,
        pgwchi "PGWCHI": 8 5 1,
        sissme "SISSME": 8 4 1,
        nsenbi "NSENBI": 8 3 1,
        idfupf "IDFUPF": 8 2 1,
        emci "EMCI": 8 1 1,
        disrei "DISREI": 9 6 1,
        ppri "PPRI": 9 5 1,
        lapcosi "LAPCOSI": 9 4 1,
        ltemsai "LTEMSAI": 9 3 1,
        srtpi "SRTPI": 9 2 1,
        upipsi "UPIPSI": 9 1 1,
    }
}

crate::macros::gtpv2c_bits! {
    /// Bearer Flags (§8.32).
    pub struct BearerFlags "8.32" octets 1 min 1 {
        asi "ASI": 0 4 1, vind "Vind": 0 3 1, vb "VB": 0 2 1, ppc "PPC": 0 1 1,
    }
}

crate::macros::gtpv2c_bits! {
    /// UE Time Zone (§8.44): the time zone (TS 24.008, 10.5.3.8) and the adjustment for
    /// daylight saving time.
    pub struct UeTimeZone "8.44" octets 2 min 2 {
        time_zone "Time Zone": 0 1 8, daylight_saving_time "Daylight Saving Time": 1 1 2,
    }
}

crate::macros::gtpv2c_bits! {
    /// Node Features (§8.83): the features that the sender supports.
    pub struct NodeFeatures "8.83" octets 1 min 1 {
        prn "PRN": 0 1 1, mabr "MABR": 0 2 1, ntsr "NTSR": 0 3 1, ciot "CIOT": 0 4 1,
        s1un "S1UN": 0 5 1, eth "ETH": 0 6 1, mtedt "MTEDT": 0 7 1, psset "PSSET": 0 8 1,
    }
}

crate::macros::gtpv2c_bits! {
    /// Allocation/Retention Priority (ARP) (§8.86).
    pub struct Arp "8.86" octets 1 min 1 {
        pci "PCI": 0 7 1, pl "PL": 0 3 4, pvi "PVI": 0 1 1,
    }
}

crate::macros::gtpv2c_bits! {
    /// EPC Timer (§8.87): a number and its unit (Table 8.87.1).
    pub struct EpcTimer "8.87" octets 1 min 1 {
        timer_unit "Timer unit": 0 6 3, timer_value "Timer value": 0 1 5,
    }
}

crate::macros::gtpv2c_bits! {
    /// Signalling Priority Indication (§8.88): whether the UE has a low access priority (LAPI).
    pub struct SignallingPriorityIndication "8.88" octets 1 min 1 {
        lapi "LAPI": 0 1 1,
    }
}

/// Whether the text is `least` to `most` decimal digits, or `least` and more.
fn is_number(text: &str, least: usize, most: Option<usize>) -> bool {
    let fits = text.len() >= least && most.is_none_or(|most| text.len() <= most);
    fits && text.bytes().all(|digit| digit.is_ascii_digit())
}

/// A value that is a name or digits. Its tree is the text, or `{"FQDN": "00"}` for octets
/// that are not valid. `{"octets": ...}` is something else: an IE that is kept as octets.
macro_rules! named_octets {
    ($($(#[$meta:meta])* $ty:ident $field:literal $clause:literal $kind:ident $(($least:literal, $most:expr))? expects $expected:literal new $new:literal;)*) => {$(
        $(#[$meta])*
        ///
        /// `{}` and `{:?}` print the text, or the octets in hexadecimal if they are not a valid one.
        #[derive(Clone, Default, PartialEq, Eq)]
        pub struct $ty<'a>(pub Octets<'a>);

        impl core::fmt::Display for $ty<'_> {
            fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                match self.text() {
                    Some(text) => f.pad(&text),
                    None => self.0.iter().try_for_each(|octet| write!(f, "{octet:02x}")),
                }
            }
        }

        impl core::fmt::Debug for $ty<'_> {
            fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                match self.text() {
                    Some(text) => write!(f, "{}({text:?})", stringify!($ty)),
                    None => write!(f, "{}({self})", stringify!($ty)),
                }
            }
        }

        impl oxirush_utils::fields::IntoOwned for $ty<'_> {
            type Owned = $ty<'static>;
            fn into_owned(self) -> $ty<'static> {
                $ty(self.0.into_owned())
            }
        }

        impl $ty<'_> {
            #[doc = concat!("Copies the borrowed octets and returns a `", stringify!($ty), "<'static>`.")]
            #[doc(alias("to_owned", "owned", "keep"))]
            pub fn into_owned(self) -> $ty<'static> {
                $ty(self.0.into_owned())
            }
        }

        oxirush_utils::fields::__pastey::paste! {
            #[doc = concat!("A [`", stringify!($ty), "`] that owns its octets, for a struct that keeps it.")]
            pub type [<Owned $ty>] = $ty<'static>;
        }

        impl<'a> Codec<'a> for $ty<'a> {
            type P = crate::Gtpv2c;

            fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(octets: &'i [u8]) -> Option<Self> {
                Some(Self(M::octets(octets)))
            }
            fn encode(&self, out: &mut alloc::vec::Vec<u8>) -> Result<(), crate::Error> {
                out.extend_from_slice(&self.0);
                Ok(())
            }
            fn encoded_len(&self) -> usize {
                self.0.len()
            }

            fn check(&self, path: &crate::check::Path<'_>, found: &mut alloc::vec::Vec<crate::check::Deviation>) {
                named_octets!(@check $kind $(($least, $most))? $expected self path found $clause);
            }
        }

        impl $ty<'_> {
            #[doc = $new]
            ///
            /// # Errors
            ///
            #[doc = concat!("[`Error::FieldValue`](crate::Error::FieldValue): the text is not ", $expected, ".")]
            pub fn new(text: &str) -> Result<Self, crate::Error> {
                named_octets!(@new $kind $(($least, $most))? text)
                    .map(|octets| Self(octets.into()))
                    .ok_or_else(|| crate::Error::FieldValue { ie: $field, expected: $expected, found: text.into() })
            }

            /// Returns the text, or `None` if the octets are not a valid one.
            pub fn text(&self) -> Option<alloc::string::String> {
                named_octets!(@text $kind $(($least, $most))? self)
            }

            /// The name of its field.
            pub(crate) const FIELDS: &'static [&'static str] = &[$field];
            /// The member of its tree when the octets are not a valid text.
            pub(crate) const MEMBERS: &'static [&'static str] = Self::FIELDS;
            /// What its tree takes.
            #[cfg(feature = "tree")]
            pub(crate) const TAKES: &'static oxirush_utils::tree::Takes = &oxirush_utils::tree::Takes::OneOf(&[
                named_octets!(@takes $kind $(($least, $most))?),
                &oxirush_utils::tree::Takes::Members(None, &[($field, &oxirush_utils::tree::Takes::Octets(None))]),
            ]);
            /// Not compared with the specification by `tests/spec.rs`.
            #[doc(hidden)]
            #[cfg(feature = "spec")]
            pub const LAYOUT: Option<&'static oxirush_utils::fields::Layout> = None;
        }

        #[cfg(feature = "tree")]
        impl oxirush_utils::tree::Tree for $ty<'_> {
            const NAME: &'static str = $field;
            fn to_tree(&self) -> oxirush_utils::tree::Value {
                named_octets!(@to_tree $kind $(($least, $most))? self $field)
            }
            fn from_tree(
                value: &oxirush_utils::tree::Value,
                reading: &mut oxirush_utils::tree::Reading,
            ) -> Result<Self, oxirush_utils::tree::Refused> {
                named_octets!(@from_tree $kind $(($least, $most))? value reading $field).map(|octets| Self(octets.into()))
            }
        }
    )*};
    (@check name $expected:literal $self:ident $path:ident $found:ident $clause:literal) => {
        oxirush_utils::fields::Field::check(&oxirush_utils::fields::Fqdn(Octets::borrowed(&$self.0)), $path, $clause, $found)
    };
    (@check digits($least:literal, $most:expr) $expected:literal $self:ident $path:ident $found:ident $clause:literal) => {
        if !$self.text().is_some_and(|text| is_number(&text, $least, $most)) {
            let rule = concat!("invalid value: expected ", $expected);
            $found.push(Deviation::new($path, $clause, DeviationKind::Rule(rule)));
        }
    };
    (@new name $text:ident) => { oxirush_utils::fields::Fqdn::new($text).ok().map(|labels| labels.0.to_vec()) };
    (@new digits($least:literal, $most:expr) $text:ident) => {
        is_number($text, $least, $most).then(|| oxirush_utils::identity::tbcd::encode($text).ok()).flatten()
    };
    (@text name $self:ident) => { oxirush_utils::fields::Fqdn(Octets::borrowed(&$self.0)).name() };
    (@text digits($least:literal, $most:expr) $self:ident) => { oxirush_utils::fields::Digits(Octets::borrowed(&$self.0)).digits() };
    (@takes name) => { &oxirush_utils::tree::Takes::Name };
    (@takes digits($least:literal, $most:expr)) => { &oxirush_utils::tree::Takes::Digits };
    (@to_tree name $self:ident $field:literal) => { oxirush_utils::fields::name_tree(&$self.0, $field) };
    (@to_tree digits($least:literal, $most:expr) $self:ident $field:literal) => {
        match oxirush_utils::fields::Digits(Octets::borrowed(&$self.0)).digits() {
            Some(digits) => oxirush_utils::tree::text(digits),
            None => oxirush_utils::tree::alternative($field, oxirush_utils::tree::octets(&$self.0)),
        }
    };
    (@from_tree name $value:ident $reading:ident $field:literal) => {
        oxirush_utils::fields::name_from_tree($value, $reading, $field)
    };
    (@from_tree digits($least:literal, $most:expr) $value:ident $reading:ident $field:literal) => {
        match $value.as_str() {
            Some(text) => oxirush_utils::identity::tbcd::encode(text).map_err(|_| $reading.mismatch("digits", $value)),
            None if $value.as_object().is_none() => Err($reading.mismatch("digits", $value)),
            None => {
                let (_, octets) = $reading.alternative($value, &[$field])?;
                $reading.within($field, octets, |octets, reading| reading.octets(octets))
            }
        }
    };
}

named_octets! {
    /// International Mobile Subscriber Identity (IMSI) (§8.3).
    Imsi "IMSI" "8.3" digits(1, Some(15)) expects "1 to 15 digits" new "Creates an IMSI from its digits.";
    /// Access Point Name (APN) (§8.6): the name of a network and its operator, such as
    /// `internet.mnc093.mcc208.gprs`.
    Apn "Access Point Name (APN)" "8.6" name expects "a name of at most 253 octets, in labels of 1 to 63"
        new "Creates an APN from its name, such as `internet.mnc093.mcc208.gprs`.";
    /// Mobile Equipment Identity (MEI) (§8.10): an IMEI or an IMEISV.
    Mei "MEI" "8.10" digits(15, Some(16)) expects "15 or 16 digits"
        new "Creates an MEI from the 15 digits of an IMEI, or the 16 of an IMEISV.";
    /// MSISDN (§8.11): the telephone number of the subscriber.
    Msisdn "MSISDN" "8.11" digits(1, None) expects "digits"
        new "Creates an MSISDN from the digits of a telephone number, with its country code.";
    /// Fully Qualified Domain Name (FQDN) (§8.66).
    Fqdn "FQDN" "8.66" name expects "a name of at most 253 octets, in labels of 1 to 63"
        new "Creates an FQDN from its text, such as `mme.example.org`.";
}

oxirush_utils::reads_itself!(Imsi<'a>, Apn<'a>, Mei<'a>, Msisdn<'a>, Fqdn<'a>);

impl FTeid {
    /// Creates the F-TEID of an interface at an IPv4 address.
    pub fn ipv4(interface_type: InterfaceType, teid: u32, address: Ipv4Addr) -> Self {
        Self {
            v4: true,
            interface_type,
            teid,
            ipv4: Some(address),
            ..Self::default()
        }
    }

    /// Creates the F-TEID of an interface at an IPv6 address.
    pub fn ipv6(interface_type: InterfaceType, teid: u32, address: Ipv6Addr) -> Self {
        Self {
            v6: true,
            interface_type,
            teid,
            ipv6: Some(address),
            ..Self::default()
        }
    }

    /// Creates the F-TEID of an interface at an IPv4 and an IPv6 address.
    pub fn dual(interface_type: InterfaceType, teid: u32, ipv4: Ipv4Addr, ipv6: Ipv6Addr) -> Self {
        Self {
            v4: true,
            v6: true,
            interface_type,
            teid,
            ipv4: Some(ipv4),
            ipv6: Some(ipv6),
            ..Self::default()
        }
    }
}

impl ServingNetwork {
    /// Creates the IE from its PLMN.
    ///
    /// ```
    /// use oxirush_gtpv2c::{Plmn, ServingNetwork};
    ///
    /// let network = ServingNetwork::new(Plmn::new("208", "93")?);
    /// assert_eq!(network.value, Plmn([0x02, 0xf8, 0x39]));
    /// # Ok::<(), oxirush_gtpv2c::identity::Error>(())
    /// ```
    pub fn new(plmn: impl Into<Plmn>) -> Self {
        Self {
            value: plmn.into(),
            ..Self::default()
        }
    }
}

impl From<Plmn> for ServingNetwork {
    fn from(plmn: Plmn) -> Self {
        Self::new(plmn)
    }
}

impl BearerLevelQualityOfService {
    /// Creates the QoS of a non-GBR bearer, from its QCI and the priority level of its ARP.
    ///
    /// The bit rates are 0. For a GBR bearer, add [`with_bitrates`](Self::with_bitrates).
    ///
    /// The flags `pci` and `pvi` are `false`: the bearer can pre-empt other bearers, and
    /// others can pre-empt it. Set a flag to `true` to disable this.
    pub fn new(qci: u8, priority_level: u8) -> Self {
        Self {
            qci,
            pl: priority_level,
            ..Self::default()
        }
    }

    /// Sets the maximum and the guaranteed bit rates, each as uplink and downlink in kbps.
    pub fn with_bitrates(mut self, mbr: (u64, u64), gbr: (u64, u64)) -> Self {
        (self.mbr_uplink, self.mbr_downlink) = (U40(mbr.0), U40(mbr.1));
        (self.gbr_uplink, self.gbr_downlink) = (U40(gbr.0), U40(gbr.1));
        self
    }
}

impl Ambr {
    /// Creates the AMBR of an APN, in kbps.
    pub fn new(uplink: u32, downlink: u32) -> Self {
        Self {
            uplink,
            downlink,
            ..Self::default()
        }
    }
}

include!("values_octets.rs");
