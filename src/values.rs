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

use crate::check::{Deviation, DeviationKind};
use crate::enums::{InterfaceType, PdnTypeValue, RatTypeValue, SelectionModeValue};
use crate::fields::{Percent, Rest, U24, U40};
use crate::{Error, Octets};

/// Nine octets of a field.
type Octets9 = [u8; 9];
/// Twelve octets of a field.
type Octets12 = [u8; 12];
use crate::macros::gtpv2c_layout;
use oxirush_utils::fields::PlmnId as Plmn;
use oxirush_utils::identity::{EpsBearerId, Pti, Rates};

gtpv2c_layout! {
    /// Aggregate Maximum Bit Rate (AMBR) (§8.7): the bit rates of an APN, in kbps.
    pub struct Ambr "8.7" { fields { uplink "APN-AMBR for uplink": u32, downlink "APN-AMBR for downlink": u32 } }
    /// Bearer Level Quality of Service (Bearer QoS) (§8.15): the QCI, the ARP and the bit
    /// rates of a bearer. The bit rates are in kbps.
    pub struct BearerLevelQualityOfService "8.15" {
        flags(u8) {
            /// The bearer cannot pre-empt others. `false` means that it can.
            pci "PCI": 7,
            /// The priority level: 1 (the highest) to 15.
            pl "PL": 3 / 4,
            /// Others cannot pre-empt the bearer. `false` means that they can.
            pvi "PVI": 1
        }
        /// The QoS class identifier (QCI), such as 9 for a default bearer.
        qci "Label (QCI)": u8,
        mbr_uplink "Maximum bit rate for uplink": U40,
        mbr_downlink "Maximum bit rate for downlink": U40,
        gbr_uplink "Guaranteed bit rate for uplink": U40,
        gbr_downlink "Guaranteed bit rate for downlink": U40,
    } check(this, path, found) {
        oxirush_utils::fields::flag_rule(this.pl == 0, path, "8.15",
            "invalid priority level: expected 1 to 15", found);
    }
    /// Flow Quality of Service (§8.16), with all four rates in kbps.
    pub struct FlowQualityOfService "8.16" {
        fields {
            qci "Label (QCI)": u8,
            mbr_uplink "Maximum bit rate for uplink": U40,
            mbr_downlink "Maximum bit rate for downlink": U40,
            gbr_uplink "Guaranteed bit rate for uplink": U40,
            gbr_downlink "Guaranteed bit rate for downlink": U40,
        }
    }
    /// The EPS GUTI in a Context Request or Identification Request (§8.47).
    ///
    /// Pass an [`identity::GutiEps`](crate::identity::GutiEps) to the message's `with_guti` method.
    pub struct Guti "8.47" {
        fields {
            plmn "PLMN": Plmn,
            mme_group_id "MME Group ID": u16,
            mme_code "MME Code": u8,
            m_tmsi "M-TMSI": u32,
        }
    } check(this, path, found) {
        if this.plmn.plmn().is_none() {
            found.push(Deviation::new(path, "8.47", DeviationKind::Rule("invalid PLMN in GUTI")));
        }
        if !this.extra.is_empty() {
            found.push(Deviation::new(path, "8.47", DeviationKind::Rule("invalid GUTI length: expected 10 octets")));
        }
    }
    /// Serving Network (§8.18): the PLMN that serves the UE.
    pub struct ServingNetwork "8.18" { fields { value "PLMN": Plmn } }
    /// Fully Qualified TEID (F-TEID) (§8.22): one end of a tunnel, with its interface, its
    /// TEID and its addresses.
    pub struct FTeid "8.22" {
        flags(u8) {
            /// The IE has an IPv4 address.
            v4 "V4": 8,
            /// The IE has an IPv6 address.
            v6 "V6": 7,
            /// The interface and the node, such as S11 and MME.
            interface_type "Interface Type": 1 / 6 as InterfaceType
        }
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
    /// PDN Type (§8.34) identifies IPv4, IPv6, IPv4v6, Non-IP or Ethernet.
    ///
    /// In a Create Session Request, use the same type as in the
    /// [PAA](crate::Paa) if present. Omit this separate IE on S2a and S2b
    /// (Table 7.2.1-1, Note 1).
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
    ($( $(#[$meta:meta])* $ty:ident($t:ty) $field:literal $clause:literal
        $(check($this:ident, $path:ident, $found:ident) $rules:block)?; )*) => {$(
        gtpv2c_layout! {
            $(#[$meta])*
            pub struct $ty $clause read value: $t { fields { value $field: $t } }
            $(check($this, $path, $found) $rules)?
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
    /// Procedure Transaction ID (§8.35). Zero means unassigned and 255 is reserved.
    ProcedureTransactionId(u8) "Procedure Transaction ID" "8.35" check(this, path, found) {
        if this.value == 255 {
            let kind = DeviationKind::ReservedValue { value: 255 };
            found.push(Deviation::new(path, "8.35", kind));
        }
    };
    /// Hop Counter for relayed identification and context requests (§8.43).
    HopCounter(u8) "Hop Counter" "8.43";
    /// Port Number (§8.56).
    PortNumber(u16) "Port Number" "8.56";
    /// APN Restriction (§8.57): a type of Table 8.57-1.
    ApnRestriction(u8) "Restriction Type value" "8.57";
    /// Node Type (§8.65): 0 for an MME, 1 for an SGSN.
    NodeType(u8) "Node Type" "8.65";
    /// Index to RAT/Frequency Selection Priority (§8.77), from 1 to 256.
    RfspIndex(u16) "RFSP Index" "8.77" check(this, path, found) {
        if !(1..=256).contains(&this.value) {
            let rule = DeviationKind::Rule("invalid RFSP Index: expected 1 to 256");
            found.push(Deviation::new(path, "8.77", rule));
        }
    };
    /// Time of the user location measurement in NTP seconds (§8.101).
    UliTimestamp(u32) "ULI Timestamp value" "8.101";
    /// Time of the trusted WLAN identification in NTP seconds (§8.110).
    TwanIdentifierTimestamp(u32) "TWAN Identifier Timestamp value" "8.110";
    /// Load or overload percentage (§8.113). Use [`Percent::effective`] for the receiver's value.
    Metric(Percent) "Metric" "8.113";
    /// The 32-bit sequence number of load or overload control information (§8.114).
    SequenceNumber(u32) "Sequence Number" "8.114";
    /// Timer value in seconds (§8.152), up to 16,777,215.
    TimerInSeconds(U24) "Timer Value" "8.152";

}

crate::macros::gtpv2c_bits! {
    /// Indication (§8.12): the flags of a message. A sender of an earlier release sends fewer
    /// octets.
    pub struct Indication "8.12" octets 10 min 1 {
        /// Dual address bearer: the PDN is IPv4v6, and all SGSNs of a later handover support it.
        daf "DAF": 0 8 1,
        /// Direct tunnel: the UE is in UTRAN, and the RNC has a direct tunnel.
        dtf "DTF": 0 7 1,
        /// Handover: the UE moves between 3GPP and non-3GPP access, or from 5GS without N26.
        hi "HI": 0 6 1,
        /// Direct forwarding: the source RAN sends the data to the target RAN without an SGW.
        dfi "DFI": 0 5 1,
        /// Operation: the SGW sends the request, or a Modify Bearer Request, on to the PGW.
        oi "OI": 0 4 1,
        /// The old MME or SGSN and its SGW support idle mode signalling reduction (ISR).
        isrsi "ISRSI": 0 3 1,
        /// ISR is active between the MME and the SGSN.
        israi "ISRAI": 0 2 1,
        /// The target node selected another SGW.
        sgwci "SGWCI": 0 1 1,
        /// The subscribed QoS changed while the UE was idle with ISR.
        sqci "SQCI": 1 8 1,
        /// The IMSI of the message is not authenticated.
        uimsi "UIMSI": 1 7 1,
        /// The SGW may change its F-TEID for the user plane in this procedure.
        cfsi "CFSI": 1 6 1,
        /// The MME or SGSN supports reports of location changes.
        crsi "CRSI": 1 5 1,
        /// Piggybacking: the node takes two messages in one datagram.
        p "P": 1 4 1,
        /// The protocol of S5/S8 is PMIP. `false` means GTP.
        pt "PT": 1 3 1,
        /// Scope: the SGW releases all the resources of the UE.
        si "SI": 1 2 1,
        /// The new MME or SGSN has authenticated the UE.
        msv "MSV": 1 1 1,
        /// The PGW requests the User Location Information.
        retloc "RetLoc": 2 8 1,
        /// The address or the port of the H(e)NB changed (BBAI information).
        pbic "PBIC": 2 7 1,
        /// The SGW failed, and the source MME or SGSN selected no other one.
        srni "SRNI": 2 6 1,
        /// The IPv6 address of the UE is static.
        s6af "S6AF": 2 5 1,
        /// The IPv4 address of the UE is static.
        s4af "S4AF": 2 4 1,
        /// Management-based MDT (Minimization of Drive Tests) is allowed.
        mbmdt "MBMDT": 2 3 1,
        /// ISR was active for the UE before it moved.
        israu "ISRAU": 2 2 1,
        /// The MME or SGSN supports reports of CSG changes.
        ccrsi "CCRSI": 2 1 1,
        /// The Presence Reporting Area information changed since the last report. For ISR only.
        cprai "CPRAI": 3 8 1,
        /// The MME released the bearers because the radio link was lost.
        arrl "ARRL": 3 7 1,
        /// The charging of the PDN connection resumes ("PDN pause off").
        ppof "PPOF": 3 6 1,
        /// The charging of the PDN connection pauses, or the PGW lets the SGW pause it.
        ppon_ppei "PPON/PPEI": 3 5 1,
        /// The node supports the pause of charging.
        ppsi "PPSI": 3 4 1,
        /// The UE did a CS fallback.
        csfbi "CSFBI": 3 3 1,
        /// The location changed since the last report. For ISR only.
        clii "CLII": 3 2 1,
        /// A CS to PS SRVCC is in progress. The SGW sends the Modify Bearer Request on to the PGW.
        cpsr "CPSR": 3 1 1,
        /// NBIFOM is supported.
        nsi "NSI": 4 8 1,
        /// The UE is available again. The PGW repeats its pending procedure.
        uasi "UASI": 4 7 1,
        /// The PDN connection is delay tolerant.
        dtci "DTCI": 4 6 1,
        /// The old SGW or the UPF has buffered downlink data.
        bdwi "BDWI": 4 5 1,
        /// A change of the subscribed QoS is still to be reported to the PGW.
        psci "PSCI": 4 4 1,
        /// The P-CSCF of the user must be restored.
        pcri "PCRI": 4 3 1,
        /// The SGW's Overload Control Information is of the node that the DNS gave.
        aosi "AOSI": 4 2 1,
        /// The PGW's Overload Control Information is of the node that the HSS or the DNS gave.
        aopi "AOPI": 4 1 1,
        /// The PGW releases the NBIFOM PDN connection over the non-3GPP access.
        roaai "ROAAI": 5 8 1,
        /// The extended PCO is supported.
        epcosi "EPCOSI": 5 7 1,
        /// The PDN connection has user data on the control plane only.
        cpopci "CPOPCI": 5 6 1,
        /// A short message for the UE is pending in the SMS-GMSC.
        pmtsmi "PMTSMI": 5 5 1,
        /// S11-U carries the user data, which the UE sends in NAS messages.
        s11tf "S11TF": 5 4 1,
        /// Signalling that the network started is pending for the PDN connection.
        pnsi "PNSI": 5 3 1,
        /// The node supports the cause "UE not authorised by OCS or external AAA Server".
        unaccsi "UNACCSI": 5 2 1,
        /// The TWAN supports the modification of a PDN connection with WLCP.
        wpmsi "WPMSI": 5 1 1,
        /// 5GS interworking works without N26. For [`n5gsiwk`](Self::n5gsiwk) only.
        n5gsnn26 "5GSNN26": 6 8 1,
        /// The UE should later return to the PLMN that it used last.
        reprefi "REPREFI": 6 7 1,
        /// The UE supports 5GS interworking, and its subscription allows it.
        n5gsiwk "5GSIWK": 6 6 1,
        /// The sender supports 15 EPS bearers, with the IDs 1 to 15.
        eevrsi "EEVRSI": 6 5 1,
        /// The UE is an LTE-M UE.
        ltemui "LTEMUI": 6 4 1,
        /// The SGW sends the RAT type LTE-M on to the PGW.
        ltempi "LTEMPI": 6 3 1,
        /// The MME supports reports of macro eNodeB changes.
        enbcrsi "ENBCRSI": 6 2 1,
        /// The SGSN starts the creation or the modification of a PDP context itself.
        tspcmi "TSPCMI": 6 1 1,
        /// Another PGW forwarded the Create Session Request.
        csrmfi "CSRMFI": 7 8 1,
        /// MT-EDT (early data to the UE) does not apply to the PDN connection.
        mtedtn "MTEDTN": 7 7 1,
        /// MT-EDT (early data to the UE) applies to the PDN connection.
        mtedta "MTEDTA": 7 6 1,
        /// The PDN connection cannot move to 5GS over N26.
        n5gnmi "N5GNMI": 7 5 1,
        /// The sender supports [`n5gcnri`](Self::n5gcnri).
        n5gcnrs "5GCNRS": 7 4 1,
        /// The PDN connection may use the 5GC. `false` counts only with [`n5gcnrs`](Self::n5gcnrs).
        n5gcnri "5GCNRI": 7 3 1,
        /// The handover is a 5G-SRVCC.
        n5srhoi "5SRHOI": 7 2 1,
        /// Ethernet PDN connections are supported.
        ethpdn "ETHPDN": 7 1 1,
        /// The PGW supports a start of the charging pause over the user plane.
        nspusi "NSPUSI": 8 8 1,
        /// The MME supports a redirection to another PGW because of the network slice.
        pgwrnsi "PGWRNSI": 8 7 1,
        /// The sender supports the restoration of PDN connections after a change of the PGW.
        rppcsi "RPPCSI": 8 6 1,
        /// The Create Session Request moves a PDN connection to a new PGW.
        pgwchi "PGWCHI": 8 5 1,
        /// The target node selected the same IWK-SCEF for monitoring events.
        sissme "SISSME": 8 4 1,
        /// The source MME sends a Handover Success to the source eNodeB.
        nsenbi "NSENBI": 8 3 1,
        /// The indirect data forwarding goes through a UPF.
        idfupf "IDFUPF": 8 2 1,
        /// The UE has an emergency PDU session.
        emci "EMCI": 8 1 1,
        /// The UE is attached for disaster roaming.
        disrei "DISREI": 9 6 1,
        /// The target MME or AMF must restore the PDN connection.
        ppri "PPRI": 9 5 1,
        /// The ePDG takes an APCO of more than 253 octets.
        lapcosi "LAPCOSI": 9 4 1,
        /// The LTE-M UE uses a satellite access.
        ltemsai "LTEMSAI": 9 3 1,
        /// The SGW sends the satellite RAT type on to the PGW.
        srtpi "SRTPI": 9 2 1,
        /// The UE, the MME and the E-UTRAN support integrity protection of user data.
        upipsi "UPIPSI": 9 1 1,
    }
}

crate::macros::gtpv2c_bits! {
    /// Bearer Flags (§8.32).
    pub struct BearerFlags "8.32" octets 1 min 1 {
        /// The core keeps the bearer, which has no radio bearer.
        asi "ASI": 0 4 1,
        /// The bearer is one of IMS video, and can move to CS with vSRVCC.
        vind "Vind": 0 3 1,
        /// The bearer is a voice bearer, for SRVCC.
        vb "VB": 0 2 1,
        /// The SGSN must not compress the payload.
        ppc "PPC": 0 1 1,
    }
}

crate::macros::gtpv2c_bits! {
    /// UE Time Zone (§8.44): the time zone (TS 24.008, 10.5.3.8) and the adjustment for
    /// daylight saving time.
    pub struct UeTimeZone "8.44" octets 2 min 2 {
        /// The time zone in quarters of an hour, in the coding of TS 24.008. It includes the
        /// daylight saving time.
        time_zone "Time Zone": 0 1 8,
        /// The hours that the time zone has for daylight saving time: 0, 1 or 2.
        daylight_saving_time "Daylight Saving Time": 1 1 2,
    }
}

crate::macros::gtpv2c_bits! {
    /// Node Features (§8.83): the features that the sender supports.
    pub struct NodeFeatures "8.83" octets 1 min 1 {
        /// PGW Restart Notification.
        prn "PRN": 0 1 1,
        /// Modify Access Bearers Request.
        mabr "MABR": 0 2 1,
        /// The restoration of a service that the network triggers.
        ntsr "NTSR": 0 3 1,
        /// Cellular IoT.
        ciot "CIOT": 0 4 1,
        /// The notification of a path failure of S1-U.
        s1un "S1UN": 0 5 1,
        /// The PDN type Ethernet.
        eth "ETH": 0 6 1,
        /// MT-EDT, early data to the UE.
        mtedt "MTEDT": 0 7 1,
        /// The set of the PGW-C/SMF.
        psset "PSSET": 0 8 1,
    }
}

crate::macros::gtpv2c_bits! {
    /// Allocation/Retention Priority (ARP) (§8.86).
    pub struct Arp "8.86" octets 1 min 1 {
        /// The bearer cannot pre-empt others. `false` means that it can.
        pci "PCI": 0 7 1,
        /// The priority level: 1 (the highest) to 15.
        pl "PL": 0 3 4,
        /// Others cannot pre-empt the bearer. `false` means that they can.
        pvi "PVI": 0 1 1,
    } check(this, path, found) {
        oxirush_utils::fields::flag_rule(this.pl == 0, path, "8.86",
            "invalid priority level: expected 1 to 15", found);
    }
}

crate::macros::gtpv2c_bits! {
    /// EPC Timer (§8.87): a number and its unit (Table 8.87.1).
    pub struct EpcTimer "8.87" octets 1 min 1 {
        /// The unit: 0 for 2 seconds, 1, 5 and 6 for a minute, 2 for 10 minutes, 3 for an hour,
        /// 4 for 10 hours, 7 for an infinite timer.
        timer_unit "Timer unit": 0 6 3,
        /// The number of units. A timer of 0 with the unit 0 is stopped.
        timer_value "Timer value": 0 1 5,
    }
}

crate::macros::gtpv2c_bits! {
    /// Signalling Priority Indication (§8.88): whether the UE has a low access priority (LAPI).
    pub struct SignallingPriorityIndication "8.88" octets 1 min 1 {
        /// The UE has a low access priority.
        lapi "LAPI": 0 1 1,
    }
}

/// Whether the text is `least` to `most` decimal digits, or `least` and more.
fn is_number(text: &str, least: usize, most: Option<usize>) -> bool {
    let fits = text.len() >= least && most.is_none_or(|most| text.len() <= most);
    fits && text.bytes().all(|digit| digit.is_ascii_digit())
}

/// The same for the digits of an IE, two in each octet, the first one in the low bits. After an
/// odd number of digits, the last octet has 15 in its high bits.
fn is_tbcd_number(octets: &[u8], least: usize, most: Option<usize>) -> bool {
    let Some((last, others)) = octets.split_last() else {
        return least == 0;
    };
    let odd = last >> 4 == 0xf;
    let digits = octets.len() * 2 - usize::from(odd);
    digits >= least
        && most.is_none_or(|most| digits <= most)
        && others
            .iter()
            .all(|octet| octet & 0xf <= 9 && octet >> 4 <= 9)
        && last & 0xf <= 9
        && (odd || last >> 4 <= 9)
}

/// A value that is a name or digits. Its tree is the text, or `{"FQDN": "00"}` for octets
/// that are not valid. `{"octets": ...}` is something else: an IE that is kept as octets.
macro_rules! named_octets {
    ($($(#[$meta:meta])* $ty:ident $field:literal $clause:literal $kind:ident $(($least:literal, $most:expr))? $(check $validate:ident)? expects $expected:literal new $new:literal;)*) => {$(
        crate::macros::gtpv2c_wrapper! {
            $(#[$meta])*
            ///
            /// `{}` and `{:?}` print the text, or the octets in hexadecimal if they are not a valid one.
            $ty {
                fn check(&self, path: &crate::check::Path<'_>, found: &mut alloc::vec::Vec<crate::check::Deviation>) {
                    named_octets!(@check $kind $(($least, $most))? $($validate)? $expected self path found $clause);
                }
            }
        }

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

        impl $ty<'_> {
            #[doc = $new]
            ///
            /// # Errors
            ///
            #[doc = concat!("[`Error::FieldValue`](crate::Error::FieldValue): the text is not ", $expected, ".")]
            pub fn new(text: &str) -> Result<Self, crate::Error> {
                named_octets!(@new $kind $(($least, $most))? text)
                    $(.filter(|labels| oxirush_utils::fields::$validate(labels).is_ok()))?
                    .map(|octets| Self(octets.into()))
                    .ok_or_else(|| crate::Error::FieldValue { ie: $field, expected: $expected, found: text.into() })
            }

            /// Returns the text, or `None` if the octets are not a valid one.
            pub fn text(&self) -> Option<alloc::string::String> {
                named_octets!(@text $kind $(($least, $most))? self)
            }

            /// The member of its tree when the octets are not a valid text.
            pub(crate) const MEMBERS: &'static [&'static str] = &[$field];
            /// What its tree takes.
            #[cfg(feature = "tree")]
            pub(crate) const TAKES: &'static oxirush_utils::tree::Takes = &oxirush_utils::tree::Takes::OneOf(&[
                named_octets!(@takes $kind $(($least, $most))?),
                &oxirush_utils::tree::Takes::Members(None, &[($field, &oxirush_utils::tree::Takes::Octets(None))]),
            ]);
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
    (@check name $validate:ident $expected:literal $self:ident $path:ident $found:ident $clause:literal) => {
        if let Err(rule) = oxirush_utils::fields::$validate(&$self.0) {
            $found.push(Deviation::new($path, $clause, DeviationKind::Rule(rule)));
        }
    };
    (@check name $expected:literal $self:ident $path:ident $found:ident $clause:literal) => {
        oxirush_utils::fields::Field::check(&oxirush_utils::fields::Fqdn(Octets::borrowed(&$self.0)), $path, $clause, $found)
    };
    (@check digits($least:literal, $most:expr) $expected:literal $self:ident $path:ident $found:ident $clause:literal) => {
        if !is_tbcd_number(&$self.0, $least, $most) {
            let rule = concat!("invalid value: expected ", $expected);
            $found.push(Deviation::new($path, $clause, DeviationKind::Rule(rule)));
        }
    };
    (@new name $text:ident) => { oxirush_utils::fields::fqdn_of($text) };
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
    Apn "Access Point Name (APN)" "8.6" name check check_full_apn
        expects "a full APN with network and operator identifiers"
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

impl From<EpsBearerId> for Ebi {
    fn from(bearer: EpsBearerId) -> Self {
        Self::from(bearer.0)
    }
}

impl From<Pti> for ProcedureTransactionId {
    fn from(pti: Pti) -> Self {
        Self::from(pti.0)
    }
}

impl FTeid {
    /// Creates the F-TEID of an interface at an IPv4 address.
    ///
    /// Compare the interface type with the IE that takes the F-TEID: `check()` does not.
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

impl From<crate::identity::GutiEps> for Guti {
    fn from(identity: crate::identity::GutiEps) -> Self {
        Self {
            plmn: identity.plmn().into(),
            mme_group_id: identity.mme_group_id(),
            mme_code: identity.mme_code(),
            m_tmsi: identity.m_tmsi(),
            ..Self::default()
        }
    }
}

impl Guti {
    /// Returns the complete EPS identity or `None` if its PLMN or length is invalid.
    ///
    /// The GTPv2-C IE starts with the PLMN. The NAS encoding has one extra
    /// octet before the PLMN.
    ///
    /// ```
    /// use oxirush_gtpv2c::{Codec, ContextRequest, identity};
    ///
    /// let plmn = identity::Plmn::new("208", "93")?;
    /// let identity = identity::GutiEps::new(plmn, 2, 1, 0x1234_5678);
    /// let request = ContextRequest::default().with_guti(identity);
    /// let guti = request.guti()?;
    /// assert_eq!(guti.identity(), Some(identity));
    /// let mut wire = Vec::new();
    /// guti.encode(&mut wire)?;
    /// assert_eq!(wire, identity.to_nas_octets()[1..]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn identity(&self) -> Option<crate::identity::GutiEps> {
        if !self.extra.is_empty() {
            return None;
        }
        Some(crate::identity::GutiEps::new(
            self.plmn.plmn()?,
            self.mme_group_id,
            self.mme_code,
            self.m_tmsi,
        ))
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
    /// Creates the QoS of a bearer from its QCI.
    ///
    /// Add the priority level of its ARP, which has no default: `check()` reports a level of 0.
    /// For a GBR bearer, add also the bit rates. They are 0 here.
    ///
    /// The flags `pci` and `pvi` are `false`: the bearer can pre-empt other bearers, and
    /// others can pre-empt it. Set a flag to `true` to disable this.
    ///
    /// ```
    /// use oxirush_gtpv2c::{BearerLevelQualityOfService, identity::Rates};
    ///
    /// // A default bearer
    /// let internet = BearerLevelQualityOfService::new(9).with_priority_level(8);
    /// // A bearer for voice, with a guaranteed bit rate
    /// let rates = Rates { uplink: 64, downlink: 64 };
    /// let voice = BearerLevelQualityOfService::new(1)
    ///     .with_priority_level(2)
    ///     .with_maximum_bitrates(rates)
    ///     .with_guaranteed_bitrates(rates);
    /// assert_eq!((internet.gbr_uplink.0, voice.gbr_uplink.0), (0, 64));
    /// ```
    pub fn new(qci: u8) -> Self {
        Self {
            qci,
            ..Self::default()
        }
    }

    /// Sets the priority level of the ARP: 1 (the highest) to 15.
    #[must_use]
    pub fn with_priority_level(mut self, level: u8) -> Self {
        self.pl = level;
        self
    }
}

impl FlowQualityOfService {
    /// Creates a flow with this QCI and zero rates.
    pub fn new(qci: u8) -> Self {
        Self {
            qci,
            ..Self::default()
        }
    }
}

macro_rules! bitrates {
    ($($quality:ident),+) => {$(
        impl $quality {
            /// Sets the maximum bit rates.
            ///
            /// `encode()` returns an error for a rate above 40 bits.
            #[must_use]
            pub fn with_maximum_bitrates(mut self, rates: Rates) -> Self {
                self.mbr_uplink = U40(rates.uplink);
                self.mbr_downlink = U40(rates.downlink);
                self
            }

            /// Sets the guaranteed bit rates.
            ///
            /// `encode()` returns an error for a rate above 40 bits.
            #[must_use]
            pub fn with_guaranteed_bitrates(mut self, rates: Rates) -> Self {
                self.gbr_uplink = U40(rates.uplink);
                self.gbr_downlink = U40(rates.downlink);
                self
            }
        }
    )+};
}

bitrates!(BearerLevelQualityOfService, FlowQualityOfService);

impl Ambr {
    /// Creates the AMBR of an APN.
    ///
    /// # Errors
    ///
    /// [`Error::FieldLength`]: a rate does not fit in 32 bits.
    pub fn new(rates: Rates) -> Result<Self, Error> {
        let too_large = |field| Error::FieldLength { ie: "AMBR", field };
        Ok(Self {
            uplink: u32::try_from(rates.uplink).map_err(|_| too_large("APN-AMBR for uplink"))?,
            downlink: u32::try_from(rates.downlink)
                .map_err(|_| too_large("APN-AMBR for downlink"))?,
            ..Self::default()
        })
    }
}

include!("values_octets.rs");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_octets_and_the_text_of_a_number_are_judged_alike() {
        let judge = |octets: &[u8]| {
            for (least, most) in [(1, Some(3)), (1, None), (3, Some(4))] {
                let text = oxirush_utils::fields::Digits(Octets::borrowed(octets)).digits();
                assert_eq!(
                    is_tbcd_number(octets, least, most),
                    text.is_some_and(|text| is_number(&text, least, most)),
                    "{octets:02x?} as {least} to {most:?} digits"
                );
            }
        };
        judge(&[]);
        for first in 0..=0xff {
            judge(&[first]);
            for second in 0..=0xff {
                judge(&[first, second]);
                judge(&[0x21, first, second]);
            }
        }
    }
}
