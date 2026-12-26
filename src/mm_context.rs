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

//! The MM Context with an EPS security context (§8.38), which S10 and N26 use.

use alloc::vec::Vec;
use core::fmt;

use crate::Error;
use crate::check::{Deviation, DeviationKind, Path, refused};
use crate::enums::{NasCipher, NasIntegrity, SecurityMode};
use crate::ie::Codec;
use oxirush_utils::fields::{IntoOwned, Octets};

/// A key. `Debug` prints its length only.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key<const N: usize>(pub [u8; N]);

impl<const N: usize> Default for Key<N> {
    fn default() -> Self {
        Self([0; N])
    }
}

impl<const N: usize> fmt::Debug for Key<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Key({N} octets)")
    }
}

impl<const N: usize> From<[u8; N]> for Key<N> {
    fn from(octets: [u8; N]) -> Self {
        Self(octets)
    }
}

/// The Next Hop key (NH) of an EPS security context, and its counter (NCC).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NextHop {
    /// NH.
    pub nh: Key<32>,
    /// NCC, of 3 bits.
    pub ncc: u8,
    /// The spare bits of the octet of NCC.
    pub spare: u8,
}

/// An authentication vector of EPS. `Debug` prints no key and no XRES.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Quadruplet<'a> {
    /// RAND.
    pub rand: [u8; 16],
    /// XRES.
    pub xres: Octets<'a>,
    /// AUTN.
    pub autn: Octets<'a>,
    /// KASME.
    pub kasme: Key<32>,
}

/// An authentication vector of UMTS. `Debug` prints no key and no XRES.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Quintuplet<'a> {
    /// RAND.
    pub rand: [u8; 16],
    /// XRES.
    pub xres: Octets<'a>,
    /// CK.
    pub ck: Key<16>,
    /// IK.
    pub ik: Key<16>,
    /// AUTN.
    pub autn: Octets<'a>,
}

impl fmt::Debug for Quadruplet<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Quadruplet")
            .field("rand", &self.rand)
            .field("xres", &format_args!("{} octets", self.xres.len()))
            .field("autn", &self.autn)
            .field("kasme", &self.kasme)
            .finish()
    }
}

impl fmt::Debug for Quintuplet<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Quintuplet")
            .field("rand", &self.rand)
            .field("xres", &format_args!("{} octets", self.xres.len()))
            .field("ck", &self.ck)
            .field("ik", &self.ik)
            .field("autn", &self.autn)
            .finish()
    }
}

/// The old EPS security context, which a Forward Relocation Request on S10 can have.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OldSecurityContext {
    /// RLOS: the UE is attached for restricted local operator services.
    pub rlos: bool,
    /// The old KSIASME, of 3 bits.
    pub ksi_asme: u8,
    /// The old NCC, of 3 bits. The receiver ignores it without the old NH.
    pub ncc: u8,
    /// The old KASME.
    pub kasme: Key<32>,
    /// The old NH (NHI_old).
    pub nh: Option<Key<32>>,
}

/// The access restrictions of the subscriber. `true` means "not allowed".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AccessRestriction {
    /// Enhanced coverage.
    pub ecna: bool,
    /// NB-IoT.
    pub nbna: bool,
    /// Handover to non-3GPP access.
    pub hnna: bool,
    /// WB-E-UTRAN.
    pub ena: bool,
    /// I-HSPA-Evolution.
    pub ina: bool,
    /// GAN.
    pub gana: bool,
    /// GERAN.
    pub gena: bool,
    /// UTRAN.
    pub una: bool,
}

impl AccessRestriction {
    #[cfg_attr(not(feature = "tree"), allow(dead_code))]
    const NAMES: [&'static str; 8] = ["ECNA", "NBNA", "HNNA", "ENA", "INA", "GANA", "GENA", "UNA"];

    fn bits(self) -> [bool; 8] {
        [
            self.ecna, self.nbna, self.hnna, self.ena, self.ina, self.gana, self.gena, self.una,
        ]
    }

    fn of(octet: u8) -> Self {
        let bit = |n: u8| octet >> n & 1 == 1;
        Self {
            ecna: bit(7),
            nbna: bit(6),
            hnna: bit(5),
            ena: bit(4),
            ina: bit(3),
            gana: bit(2),
            gena: bit(1),
            una: bit(0),
        }
    }

    fn octet(self) -> u8 {
        self.bits()
            .iter()
            .fold(0, |octet, bit| octet << 1 | u8::from(*bit))
    }
}

/// The aggregate maximum bit rate of a UE (UE-AMBR), in kbps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UeAmbr {
    /// The bit rate from the UE.
    pub uplink: u32,
    /// The bit rate to the UE.
    pub downlink: u32,
}

/// The last fields of an MM Context, which later releases added.
///
/// A sender of an earlier release leaves them out. A field that is `None` before one that is
/// `Some` is written with a length of 0, and decodes as empty octets (§8.38).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MmContextLaterFields<'a> {
    /// Voice Domain Preference and UE's Usage Setting (TS 24.008, 10.5.5.28).
    pub voice_domain_preference: Option<Octets<'a>>,
    /// UE Radio Capability for Paging information.
    pub ue_radio_capability_for_paging: Option<Octets<'a>>,
    /// Extended Access Restriction Data.
    pub extended_access_restriction: Option<Octets<'a>>,
    /// UE additional security capability (TS 24.301, 9.9.3.53).
    pub ue_additional_security_capability: Option<Octets<'a>>,
    /// UE NR security capability (TS 24.501, 9.11.3.54).
    pub ue_nr_security_capability: Option<Octets<'a>>,
    /// APN Rate Control Statuses.
    pub apn_rate_control_statuses: Option<Octets<'a>>,
    /// Core Network Restrictions.
    pub core_network_restrictions: Option<Octets<'a>>,
    /// UE Radio Capability ID.
    pub ue_radio_capability_id: Option<Octets<'a>>,
    /// The last octet: TRIDI (bit 3), ENSCT (bits 2 and 1) and spare bits.
    pub octet_a: Option<u8>,
}

/// MM Context with an EPS security context (§8.38): the keys, the NAS COUNTs and the
/// capabilities of a UE.
///
/// When the UE moves, its MME or AMF sends it to the next one. `Debug` prints no key and no
/// authentication vector.
#[derive(Clone, PartialEq, Eq)]
pub struct MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'a> {
    /// The security mode. For this context, it is
    /// [`SecurityMode::EpsSecurityContextAndQuadruplets`], the default.
    pub security_mode: SecurityMode,
    /// KSIASME, of 3 bits.
    pub ksi_asme: u8,
    /// The NAS integrity algorithm in use.
    pub used_nas_integrity: NasIntegrity,
    /// The NAS ciphering algorithm in use.
    pub used_nas_cipher: NasCipher,
    /// The downlink NAS COUNT of the next NAS message, of 24 bits.
    pub nas_downlink_count: u32,
    /// The largest uplink NAS COUNT of a NAS message whose integrity was verified, of 24
    /// bits.
    pub nas_uplink_count: u32,
    /// KASME.
    pub kasme: Key<32>,
    /// The unused authentication vectors of EPS, at most 5.
    pub quadruplets: Vec<Quadruplet<'a>>,
    /// The unused authentication vectors of UMTS. A sender must leave them out (§8.38).
    pub quintuplets: Vec<Quintuplet<'a>>,
    /// The DRX parameter (TS 24.008, 10.5.5.6).
    pub drx_parameter: Option<[u8; 2]>,
    /// NH and NCC.
    pub nh: Option<NextHop>,
    /// The UE-AMBR of the subscription.
    pub subscribed_ue_ambr: Option<UeAmbr>,
    /// The UE-AMBR that the MME used.
    pub used_ue_ambr: Option<UeAmbr>,
    /// UE Network Capability (TS 24.301, 9.9.3.34).
    pub ue_network_capability: Octets<'a>,
    /// MS Network Capability (TS 24.008, 10.5.5.12).
    pub ms_network_capability: Octets<'a>,
    /// The Mobile Equipment Identity, encoded as in §8.10.
    pub mei: Octets<'a>,
    /// The access restrictions of the subscriber.
    pub access_restriction: AccessRestriction,
    /// The old EPS security context, only for a Forward Relocation Request on S10.
    /// Always omit this on N26. An MME sender F-TEID can identify either interface.
    pub old_security_context: Option<OldSecurityContext>,
    /// The fields that later releases added.
    pub later: MmContextLaterFields<'a>,
    /// Octets of a later release.
    pub extra: Octets<'a>,
}

impl Default for MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'_> {
    fn default() -> Self {
        Self {
            security_mode: SecurityMode::EpsSecurityContextAndQuadruplets,
            ksi_asme: 0,
            used_nas_integrity: NasIntegrity::default(),
            used_nas_cipher: NasCipher::default(),
            nas_downlink_count: 0,
            nas_uplink_count: 0,
            kasme: Key::default(),
            quadruplets: Vec::new(),
            quintuplets: Vec::new(),
            drx_parameter: None,
            nh: None,
            subscribed_ue_ambr: None,
            used_ue_ambr: None,
            ue_network_capability: Octets::default(),
            ms_network_capability: Octets::default(),
            mei: Octets::default(),
            access_restriction: AccessRestriction::default(),
            old_security_context: None,
            later: MmContextLaterFields::default(),
            extra: Octets::default(),
        }
    }
}

impl fmt::Debug for MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'_> {
    /// Prints the number of vectors, and no key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MmContextEpsSecurityContextQuadrupletsAndQuintuplets")
            .field("security_mode", &self.security_mode)
            .field("ksi_asme", &self.ksi_asme)
            .field("used_nas_integrity", &self.used_nas_integrity)
            .field("used_nas_cipher", &self.used_nas_cipher)
            .field("nas_downlink_count", &self.nas_downlink_count)
            .field("nas_uplink_count", &self.nas_uplink_count)
            .field("quadruplets", &self.quadruplets.len())
            .field("quintuplets", &self.quintuplets.len())
            .field("nh", &self.nh.is_some())
            .field("old_security_context", &self.old_security_context.is_some())
            .finish_non_exhaustive()
    }
}

impl IntoOwned for Quadruplet<'_> {
    type Owned = Quadruplet<'static>;
    fn into_owned(self) -> Quadruplet<'static> {
        Quadruplet {
            rand: self.rand,
            xres: IntoOwned::into_owned(self.xres),
            autn: IntoOwned::into_owned(self.autn),
            kasme: self.kasme,
        }
    }
}

impl Quadruplet<'_> {
    /// Copies the borrowed octets and returns a `Quadruplet<'static>`.
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> Quadruplet<'static> {
        IntoOwned::into_owned(self)
    }
}

/// A [`Quadruplet`] that owns its octets, for a struct that keeps it.
pub type OwnedQuadruplet = Quadruplet<'static>;

impl IntoOwned for Quintuplet<'_> {
    type Owned = Quintuplet<'static>;
    fn into_owned(self) -> Quintuplet<'static> {
        Quintuplet {
            rand: self.rand,
            xres: IntoOwned::into_owned(self.xres),
            ck: self.ck,
            ik: self.ik,
            autn: IntoOwned::into_owned(self.autn),
        }
    }
}

impl Quintuplet<'_> {
    /// Copies the borrowed octets and returns a `Quintuplet<'static>`.
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> Quintuplet<'static> {
        IntoOwned::into_owned(self)
    }
}

/// A [`Quintuplet`] that owns its octets, for a struct that keeps it.
pub type OwnedQuintuplet = Quintuplet<'static>;

impl IntoOwned for MmContextLaterFields<'_> {
    type Owned = MmContextLaterFields<'static>;
    fn into_owned(self) -> MmContextLaterFields<'static> {
        MmContextLaterFields {
            voice_domain_preference: IntoOwned::into_owned(self.voice_domain_preference),
            ue_radio_capability_for_paging: IntoOwned::into_owned(
                self.ue_radio_capability_for_paging,
            ),
            extended_access_restriction: IntoOwned::into_owned(self.extended_access_restriction),
            ue_additional_security_capability: IntoOwned::into_owned(
                self.ue_additional_security_capability,
            ),
            ue_nr_security_capability: IntoOwned::into_owned(self.ue_nr_security_capability),
            apn_rate_control_statuses: IntoOwned::into_owned(self.apn_rate_control_statuses),
            core_network_restrictions: IntoOwned::into_owned(self.core_network_restrictions),
            ue_radio_capability_id: IntoOwned::into_owned(self.ue_radio_capability_id),
            octet_a: self.octet_a,
        }
    }
}

impl MmContextLaterFields<'_> {
    /// Copies the borrowed octets and returns a `MmContextLaterFields<'static>`.
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> MmContextLaterFields<'static> {
        IntoOwned::into_owned(self)
    }
}

/// A [`MmContextLaterFields`] that owns its octets, for a struct that keeps it.
pub type OwnedMmContextLaterFields = MmContextLaterFields<'static>;

impl IntoOwned for MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'_> {
    type Owned = MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'static>;
    fn into_owned(self) -> MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'static> {
        MmContextEpsSecurityContextQuadrupletsAndQuintuplets {
            security_mode: self.security_mode,
            ksi_asme: self.ksi_asme,
            used_nas_integrity: self.used_nas_integrity,
            used_nas_cipher: self.used_nas_cipher,
            nas_downlink_count: self.nas_downlink_count,
            nas_uplink_count: self.nas_uplink_count,
            kasme: self.kasme,
            quadruplets: IntoOwned::into_owned(self.quadruplets),
            quintuplets: IntoOwned::into_owned(self.quintuplets),
            drx_parameter: self.drx_parameter,
            nh: self.nh,
            subscribed_ue_ambr: self.subscribed_ue_ambr,
            used_ue_ambr: self.used_ue_ambr,
            ue_network_capability: IntoOwned::into_owned(self.ue_network_capability),
            ms_network_capability: IntoOwned::into_owned(self.ms_network_capability),
            mei: IntoOwned::into_owned(self.mei),
            access_restriction: self.access_restriction,
            old_security_context: self.old_security_context,
            later: IntoOwned::into_owned(self.later),
            extra: IntoOwned::into_owned(self.extra),
        }
    }
}

impl MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'_> {
    /// Copies the borrowed octets and returns a `MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'static>`.
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'static> {
        IntoOwned::into_owned(self)
    }
}

/// A [`MmContextEpsSecurityContextQuadrupletsAndQuintuplets`] that owns its octets, for a struct that keeps it.
pub type OwnedMmContextEpsSecurityContextQuadrupletsAndQuintuplets =
    MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'static>;

/// The six type alternatives in the registry share a single MM Context row (§8.38).
fn context_types<'a, S: oxirush_utils::tables::Scope<'a, P = crate::Gtpv2c>>(scope: &S) -> usize {
    // A malformed IE is present. Its value has a separate check (§7.7.7–8).
    (103..=108)
        .filter(|&kind| {
            scope.count((kind, 0)) != 0
                || scope
                    .raw()
                    .iter()
                    .any(|ie| (ie.ie_type, ie.instance) == (kind, 0))
        })
        .count()
}

pub(crate) fn check_message(
    body: &crate::Body<'_>,
    context: crate::check::Context,
    found: &mut Vec<Deviation>,
) {
    use crate::{Body, InterfaceType};

    // Name the EPS type when the entire row is missing.
    let ie = (107, 0);
    let (types, missing, eps, sender) = match body {
        Body::ForwardRelocationRequest(request) => (
            context_types(request.as_ref()),
            Some(DeviationKind::MandatoryMissing { ie }),
            request.mme_sgsn_amf_ue_mm_context_eps.as_ref(),
            request.sender_f_teid_for_control_plane.as_ref(),
        ),
        Body::ContextResponse(response) => (
            context_types(response.as_ref()),
            crate::registry::accepted(&response.cause)
                .then_some(DeviationKind::ConditionalMissing { ie }),
            response.mme_sgsn_amf_ue_mm_context_eps.as_ref(),
            response.sender_f_teid_for_control_plane.as_ref(),
        ),
        Body::IdentificationResponse(response) => (
            context_types(response.as_ref()),
            None,
            response.mme_sgsn_ue_mm_context_eps.as_ref(),
            None,
        ),
        _ => return,
    };
    if types == 0 {
        if let Some(kind) = missing {
            let mut missing = Deviation::new("/gtpv2c", "7.7.6", kind);
            missing.cause = context.cause(true);
            found.push(missing);
        }
        return;
    }
    let table = body.table().expect("MM Context belongs to a message table");
    if types > 1 {
        let rule = DeviationKind::Rule("expected one MM Context type, found several");
        found.push(Deviation::new("/gtpv2c", table.id, rule));
    }
    let Some(eps) = eps else { return };
    let interface = sender.map(|f| f.interface_type);
    let amf = interface == Some(InterfaceType::N26AmfGtpC);
    // Type 12 identifies an MME on S10 or N26. Only the endpoint can distinguish them.
    let s10_possible = matches!(body, Body::ForwardRelocationRequest(_))
        && interface.is_none_or(|i| i == InterfaceType::S10N26MmeGtpC);
    let mut report = |field, rule| {
        let parent = Path::Row {
            parent: &Path::Root("/gtpv2c"),
            row: table.row_of(ie).expect("EPS MM Context row").name,
            nth: None,
        };
        let path = Path::Row {
            parent: &parent,
            row: field,
            nth: None,
        };
        let mut wrong = Deviation::new(path, "8.38", DeviationKind::Rule(rule));
        wrong.cause = context.cause(false);
        wrong.ie = Some(ie);
        found.push(wrong);
    };
    if !s10_possible && eps.old_security_context.is_some() {
        report(
            "Old EPS Security Context",
            "only a Forward Relocation Request on S10 can contain an old EPS security context",
        );
    }
    if amf && !eps.quadruplets.is_empty() {
        report(
            "Authentication Quadruplet",
            "an AMF must omit authentication quadruplets",
        );
    }
    if amf && eps.used_ue_ambr.is_some() {
        report("Uplink Used UE AMBR", "an AMF must omit the used UE-AMBR");
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }
    fn octet(&mut self) -> Option<u8> {
        self.take(1).map(|octets| octets[0])
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn u24(&mut self) -> Option<u32> {
        self.take(3)
            .map(|o| u32::from_be_bytes([0, o[0], o[1], o[2]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.array::<4>().map(u32::from_be_bytes)
    }
    fn ue_ambr(&mut self) -> Option<UeAmbr> {
        let (uplink, downlink) = (self.u32()?, self.u32()?);
        Some(UeAmbr { uplink, downlink })
    }
    fn lv8<'o, M: oxirush_utils::fields::MakeOctets<'a, 'o>>(&mut self) -> Option<Octets<'o>> {
        let length = self.octet()?;
        self.take(usize::from(length)).map(M::octets)
    }
    fn lv16<'o, M: oxirush_utils::fields::MakeOctets<'a, 'o>>(&mut self) -> Option<Octets<'o>> {
        let length = u16::from_be_bytes(self.array::<2>()?);
        self.take(usize::from(length)).map(M::octets)
    }
    /// A field of a later release, or `None` if the octets end before it.
    fn later<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        match self.0.is_empty() {
            true => Some(None),
            false => read(self).map(Some),
        }
    }
}

fn too_long(field: &'static str) -> Error {
    Error::FieldLength { ie: IE, field }
}

fn lv8(field: &'static str, octets: &Octets, out: &mut Vec<u8>) -> Result<(), Error> {
    out.push(u8::try_from(octets.len()).map_err(|_| too_long(field))?);
    out.extend_from_slice(octets);
    Ok(())
}

fn lv16(field: &'static str, octets: &Octets, out: &mut Vec<u8>) -> Result<(), Error> {
    let length = u16::try_from(octets.len()).map_err(|_| too_long(field))?;
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(octets);
    Ok(())
}

const IE: &str = "MM Context (EPS Security Context, Quadruplets and Quintuplets)";

impl<'a> Codec<'a> for MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'a> {
    type P = crate::Gtpv2c;
    const SECRET: bool = true;

    fn decode_with<'i, M: oxirush_utils::fields::MakeOctets<'i, 'a>>(
        octets: &'i [u8],
    ) -> Option<Self> {
        let mut r = Reader(octets);
        let [o5, o6, o7] = r.array::<3>()?;
        let (nhi, drxi) = (o5 & 0x10 != 0, o5 & 0x08 != 0);
        let (quintuplets, quadruplets) = (o6 >> 5, o6 >> 2 & 0x07);
        let (uambri, osci, sambri) = (o6 & 0x02 != 0, o6 & 0x01 != 0, o7 & 0x80 != 0);
        let mut value = Self {
            security_mode: SecurityMode::from_value(o5 >> 5),
            ksi_asme: o5 & 0x07,
            used_nas_integrity: NasIntegrity::from_value(o7 >> 4 & 0x07),
            used_nas_cipher: NasCipher::from_value(o7 & 0x0f),
            nas_downlink_count: r.u24()?,
            nas_uplink_count: r.u24()?,
            kasme: Key(r.array()?),
            ..Self::default()
        };
        for _ in 0..quadruplets {
            value.quadruplets.push(Quadruplet {
                rand: r.array()?,
                xres: r.lv8::<M>()?,
                autn: r.lv8::<M>()?,
                kasme: Key(r.array()?),
            });
        }
        for _ in 0..quintuplets {
            value.quintuplets.push(Quintuplet {
                rand: r.array()?,
                xres: r.lv8::<M>()?,
                ck: Key(r.array()?),
                ik: Key(r.array()?),
                autn: r.lv8::<M>()?,
            });
        }
        value.drx_parameter = if drxi { Some(r.array()?) } else { None };
        value.nh = if nhi {
            let (nh, octet) = (Key(r.array()?), r.octet()?);
            Some(NextHop {
                nh,
                ncc: octet & 0x07,
                spare: octet >> 3,
            })
        } else {
            None
        };
        value.subscribed_ue_ambr = if sambri { Some(r.ue_ambr()?) } else { None };
        value.used_ue_ambr = if uambri { Some(r.ue_ambr()?) } else { None };
        value.ue_network_capability = r.lv8::<M>()?;
        value.ms_network_capability = r.lv8::<M>()?;
        value.mei = r.lv8::<M>()?;
        value.access_restriction = AccessRestriction::of(r.octet()?);
        if osci {
            let s = r.octet()?;
            value.old_security_context = Some(OldSecurityContext {
                rlos: s & 0x40 != 0,
                ksi_asme: s >> 3 & 0x07,
                ncc: s & 0x07,
                kasme: Key(r.array()?),
                nh: if s & 0x80 != 0 {
                    Some(Key(r.array()?))
                } else {
                    None
                },
            });
        }
        let later = &mut value.later;
        later.voice_domain_preference = r.later(Reader::lv8::<M>)?;
        later.ue_radio_capability_for_paging = r.later(Reader::lv16::<M>)?;
        later.extended_access_restriction = r.later(Reader::lv8::<M>)?;
        later.ue_additional_security_capability = r.later(Reader::lv8::<M>)?;
        later.ue_nr_security_capability = r.later(Reader::lv8::<M>)?;
        later.apn_rate_control_statuses = r.later(Reader::lv16::<M>)?;
        later.core_network_restrictions = r.later(Reader::lv8::<M>)?;
        later.ue_radio_capability_id = r.later(Reader::lv8::<M>)?;
        later.octet_a = r.later(Reader::octet)?;
        value.extra = M::octets(r.0);
        Some(value)
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let fits = |value: u32, bits: u32, field: &'static str| match value >> bits {
            0 => Ok(()),
            _ => Err(too_long(field)),
        };
        fits(self.security_mode.value().into(), 3, "Security Mode")?;
        fits(self.ksi_asme.into(), 3, "KSIASME")?;
        fits(
            self.used_nas_integrity.value().into(),
            3,
            "Used NAS integrity protection algorithm",
        )?;
        fits(self.used_nas_cipher.value().into(), 4, "Used NAS Cipher")?;
        fits(self.nas_downlink_count, 24, "NAS Downlink Count")?;
        fits(self.nas_uplink_count, 24, "NAS Uplink Count")?;
        let count = |n: usize, field| {
            let count = u8::try_from(n).ok().filter(|n| *n < 8);
            count.ok_or(too_long(field))
        };
        let quadruplets = count(self.quadruplets.len(), "Authentication Quadruplet")?;
        let quintuplets = count(self.quintuplets.len(), "Authentication Quintuplet")?;
        out.push(
            self.security_mode.value() << 5
                | u8::from(self.nh.is_some()) << 4
                | u8::from(self.drx_parameter.is_some()) << 3
                | self.ksi_asme,
        );
        out.push(
            quintuplets << 5
                | quadruplets << 2
                | u8::from(self.used_ue_ambr.is_some()) << 1
                | u8::from(self.old_security_context.is_some()),
        );
        out.push(
            u8::from(self.subscribed_ue_ambr.is_some()) << 7
                | self.used_nas_integrity.value() << 4
                | self.used_nas_cipher.value(),
        );
        out.extend_from_slice(&self.nas_downlink_count.to_be_bytes()[1..]);
        out.extend_from_slice(&self.nas_uplink_count.to_be_bytes()[1..]);
        out.extend_from_slice(&self.kasme.0);
        for q in &self.quadruplets {
            out.extend_from_slice(&q.rand);
            lv8("XRES", &q.xres, out)?;
            lv8("AUTN", &q.autn, out)?;
            out.extend_from_slice(&q.kasme.0);
        }
        for q in &self.quintuplets {
            out.extend_from_slice(&q.rand);
            lv8("XRES", &q.xres, out)?;
            out.extend_from_slice(&q.ck.0);
            out.extend_from_slice(&q.ik.0);
            lv8("AUTN", &q.autn, out)?;
        }
        if let Some(drx) = &self.drx_parameter {
            out.extend_from_slice(drx);
        }
        if let Some(next) = &self.nh {
            fits(next.ncc.into(), 3, "NCC")?;
            fits(next.spare.into(), 5, "the spare bits of NCC")?;
            out.extend_from_slice(&next.nh.0);
            out.push(next.spare << 3 | next.ncc);
        }
        let ambrs = [self.subscribed_ue_ambr, self.used_ue_ambr];
        for ambr in ambrs.into_iter().flatten() {
            out.extend_from_slice(&ambr.uplink.to_be_bytes());
            out.extend_from_slice(&ambr.downlink.to_be_bytes());
        }
        lv8("UE Network Capability", &self.ue_network_capability, out)?;
        lv8("MS Network Capability", &self.ms_network_capability, out)?;
        lv8("Mobile Equipment Identity (MEI)", &self.mei, out)?;
        out.push(self.access_restriction.octet());
        if let Some(old) = &self.old_security_context {
            fits(old.ksi_asme.into(), 3, "old KSIASME")?;
            fits(old.ncc.into(), 3, "old NCC")?;
            out.push(
                u8::from(old.nh.is_some()) << 7
                    | u8::from(old.rlos) << 6
                    | old.ksi_asme << 3
                    | old.ncc,
            );
            out.extend_from_slice(&old.kasme.0);
            if let Some(nh) = &old.nh {
                out.extend_from_slice(&nh.0);
            }
        }
        self.later.encode(out)?;
        if !self.extra.is_empty() && self.later.octet_a.is_none() {
            return Err(Error::Inconsistent {
                ie: IE,
                field: "the octets of a later release",
                clause: "8.38",
            });
        }
        out.extend_from_slice(&self.extra);
        Ok(())
    }

    fn encoded_len(&self) -> usize {
        let mut out = Vec::new();
        let _ = self.encode(&mut out);
        out.len()
    }

    fn check(&self, path: &Path<'_>, found: &mut Vec<Deviation>) {
        refused(path, "8.38", self.encode(&mut Vec::new()), found);
        let rule = |what| Deviation::new(path, "8.38", DeviationKind::Rule(what));
        if self.security_mode != SecurityMode::EpsSecurityContextAndQuadruplets {
            found.push(rule("invalid Security Mode: expected 4 (Table 8.38-1)"));
        }
        if self.quadruplets.len() > 5 {
            found.push(rule("too many Quadruplets: expected at most 5"));
        }
        if !self.quintuplets.is_empty() {
            found.push(rule("unexpected Quintuplets: a sender must leave them out"));
        }
        let spare_nh = self.nh.is_some_and(|next| next.spare != 0);
        let spare_a = self.later.octet_a.is_some_and(|octet| octet > 0x07);
        if spare_nh || spare_a {
            found.push(Deviation::new(path, "8.38", DeviationKind::SpareBits));
        }
    }
}

impl<'a> MmContextLaterFields<'a> {
    /// Writes the fields in order. A missing field before the last one is written with a
    /// length of 0 (§8.38).
    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        const NARROW: bool = false;
        const WIDE: bool = true;
        let fields = [
            (
                &self.voice_domain_preference,
                NARROW,
                "Voice Domain Preference and UE's Usage Setting",
            ),
            (
                &self.ue_radio_capability_for_paging,
                WIDE,
                "UE Radio Capability for Paging information",
            ),
            (
                &self.extended_access_restriction,
                NARROW,
                "Extended Access Restriction Data",
            ),
            (
                &self.ue_additional_security_capability,
                NARROW,
                "UE additional security capability",
            ),
            (
                &self.ue_nr_security_capability,
                NARROW,
                "UE NR security capability",
            ),
            (
                &self.apn_rate_control_statuses,
                WIDE,
                "APN Rate Control Statuses",
            ),
            (
                &self.core_network_restrictions,
                NARROW,
                "Core Network Restrictions",
            ),
            (
                &self.ue_radio_capability_id,
                NARROW,
                "UE Radio Capability ID",
            ),
        ];
        let written = match self.octet_a {
            Some(_) => fields.len(),
            None => fields
                .iter()
                .rposition(|(octets, ..)| octets.is_some())
                .map_or(0, |last| last + 1),
        };
        let empty = Octets::default();
        for (octets, wide, name) in &fields[..written] {
            let octets = octets.as_ref().unwrap_or(&empty);
            match *wide {
                WIDE => lv16(name, octets, out)?,
                NARROW => lv8(name, octets, out)?,
            }
        }
        if let Some(octet) = self.octet_a {
            out.push(octet);
        }
        Ok(())
    }
}

impl<'a> MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'a> {
    /// The names of its fields in its tree.
    pub(crate) const FIELDS: &'static [&'static str] = &[
        "Security Mode",
        "KSIASME",
        "Used NAS integrity protection algorithm",
        "Used NAS Cipher",
        "NAS Downlink Count",
        "NAS Uplink Count",
        "KASME",
        "Authentication Quadruplet",
        "Authentication Quintuplet",
        "DRX parameter",
        "NH",
        "NCC",
        "Uplink Subscribed UE AMBR",
        "Downlink Subscribed UE AMBR",
        "Uplink Used UE AMBR",
        "Downlink Used UE AMBR",
        "UE Network Capability",
        "MS Network Capability",
        "Mobile Equipment Identity (MEI)",
        "Access restriction data",
        "Old EPS Security Context",
        "Voice Domain Preference and UE's Usage Setting",
        "UE Radio Capability for Paging information",
        "Extended Access Restriction Data",
        "UE additional security capability",
        "UE NR security capability",
        "APN Rate Control Statuses",
        "Core Network Restrictions",
        "UE Radio Capability ID",
        "Octet a",
        "unknown octets",
    ];
    /// The members of its tree.
    pub(crate) const MEMBERS: &'static [&'static str] = Self::FIELDS;
    /// What its tree takes: an object of its fields.
    #[cfg(feature = "tree")]
    pub(crate) const TAKES: &'static oxirush_utils::tree::Takes =
        &oxirush_utils::tree::Takes::Members(None, &[]);
    /// Not compared with the specification by `tests/spec.rs`.
    #[doc(hidden)]
    #[cfg(feature = "spec")]
    pub const LAYOUT: Option<&'static oxirush_utils::fields::Layout> = None;
}

#[cfg(feature = "tree")]
mod tree_form {
    use oxirush_utils::fields::FieldTree;
    use oxirush_utils::tree::{self, Members, Reading, Refused, Tree, Value};

    use super::*;

    const QUADRUPLET: &[&str] = &["RAND", "XRES", "AUTN", "KASME"];
    const QUINTUPLET: &[&str] = &["RAND", "XRES", "CK", "IK", "AUTN"];
    const OLD: &[&str] = &["RLOS", "old KSIASME", "old NCC", "old KASME", "old NH"];

    fn flags(restriction: AccessRestriction) -> Value {
        let mut members = Members::new();
        for (name, set) in AccessRestriction::NAMES.iter().zip(restriction.bits()) {
            if set {
                members.put(*name, Value::Bool(true));
            }
        }
        members.finish()
    }

    impl Tree for MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'_> {
        const NAME: &'static str = IE;

        fn to_tree(&self) -> Value {
            let n = |value: u32| tree::unsigned(value.into());
            let mut m = Members::new();
            m.put("Security Mode", self.security_mode.to_tree());
            m.put("KSIASME", n(self.ksi_asme.into()));
            m.put(
                "Used NAS integrity protection algorithm",
                self.used_nas_integrity.to_tree(),
            );
            m.put("Used NAS Cipher", self.used_nas_cipher.to_tree());
            m.put("NAS Downlink Count", n(self.nas_downlink_count));
            m.put("NAS Uplink Count", n(self.nas_uplink_count));
            m.put("KASME", tree::octets(&self.kasme.0));
            if !self.quadruplets.is_empty() {
                let entries = self.quadruplets.iter().map(|q| {
                    let mut e = Members::new();
                    e.put("RAND", tree::octets(&q.rand));
                    e.put("XRES", tree::octets(&q.xres));
                    e.put("AUTN", tree::octets(&q.autn));
                    e.put("KASME", tree::octets(&q.kasme.0));
                    e.finish()
                });
                m.put("Authentication Quadruplet", Value::Array(entries.collect()));
            }
            if !self.quintuplets.is_empty() {
                let entries = self.quintuplets.iter().map(|q| {
                    let mut e = Members::new();
                    e.put("RAND", tree::octets(&q.rand));
                    e.put("XRES", tree::octets(&q.xres));
                    e.put("CK", tree::octets(&q.ck.0));
                    e.put("IK", tree::octets(&q.ik.0));
                    e.put("AUTN", tree::octets(&q.autn));
                    e.finish()
                });
                m.put("Authentication Quintuplet", Value::Array(entries.collect()));
            }
            m.put_optional(
                "DRX parameter",
                self.drx_parameter.map(|drx| tree::octets(&drx)),
            );
            if let Some(next) = &self.nh {
                m.put("NH", tree::octets(&next.nh.0));
                m.put("NCC", n(u32::from(next.spare) << 3 | u32::from(next.ncc)));
            }
            if let Some(ambr) = self.subscribed_ue_ambr {
                m.put("Uplink Subscribed UE AMBR", n(ambr.uplink));
                m.put("Downlink Subscribed UE AMBR", n(ambr.downlink));
            }
            if let Some(ambr) = self.used_ue_ambr {
                m.put("Uplink Used UE AMBR", n(ambr.uplink));
                m.put("Downlink Used UE AMBR", n(ambr.downlink));
            }
            m.put(
                "UE Network Capability",
                tree::octets(&self.ue_network_capability),
            );
            m.put(
                "MS Network Capability",
                tree::octets(&self.ms_network_capability),
            );
            m.put("Mobile Equipment Identity (MEI)", tree::octets(&self.mei));
            m.put("Access restriction data", flags(self.access_restriction));
            if let Some(old) = &self.old_security_context {
                let mut e = Members::new();
                if old.rlos {
                    e.put("RLOS", Value::Bool(true));
                }
                e.put("old KSIASME", n(old.ksi_asme.into()));
                e.put("old NCC", n(old.ncc.into()));
                e.put("old KASME", tree::octets(&old.kasme.0));
                e.put_optional("old NH", old.nh.map(|nh| tree::octets(&nh.0)));
                m.put("Old EPS Security Context", e.finish());
            }
            let l = &self.later;
            let later = [
                (
                    "Voice Domain Preference and UE's Usage Setting",
                    &l.voice_domain_preference,
                ),
                (
                    "UE Radio Capability for Paging information",
                    &l.ue_radio_capability_for_paging,
                ),
                (
                    "Extended Access Restriction Data",
                    &l.extended_access_restriction,
                ),
                (
                    "UE additional security capability",
                    &l.ue_additional_security_capability,
                ),
                ("UE NR security capability", &l.ue_nr_security_capability),
                ("APN Rate Control Statuses", &l.apn_rate_control_statuses),
                ("Core Network Restrictions", &l.core_network_restrictions),
                ("UE Radio Capability ID", &l.ue_radio_capability_id),
            ];
            for (name, octets) in later {
                m.put_optional(name, octets.as_ref().map(|octets| tree::octets(octets)));
            }
            m.put_optional("Octet a", l.octet_a.map(|octet| n(octet.into())));
            if !self.extra.is_empty() {
                m.put("unknown octets", tree::octets(&self.extra));
            }
            m.finish()
        }

        fn from_tree(value: &Value, reading: &mut Reading) -> Result<Self, Refused> {
            let read = reading.members(value, Self::FIELDS)?;
            let n =
                |reading: &mut Reading, value: &Value, most: u64| reading.unsigned(value, 0, most);
            let octets =
                |value: &Value, reading: &mut Reading| reading.octets(value).map(Octets::from);
            let small = |name, most, reading: &mut Reading| {
                reading.member(&read, name, |v, r| n(r, v, most))
            };
            let mut ctx = Self {
                security_mode: reading.member(&read, "Security Mode", SecurityMode::from_tree)?,
                ksi_asme: small("KSIASME", 7, reading)? as u8,
                used_nas_integrity: reading.member(
                    &read,
                    "Used NAS integrity protection algorithm",
                    NasIntegrity::from_tree,
                )?,
                used_nas_cipher: reading.member(&read, "Used NAS Cipher", NasCipher::from_tree)?,
                nas_downlink_count: small("NAS Downlink Count", 0xff_ffff, reading)? as u32,
                nas_uplink_count: small("NAS Uplink Count", 0xff_ffff, reading)? as u32,
                kasme: Key(reading.member(&read, "KASME", |v, r| r.octet_array(v))?),
                ..Self::default()
            };
            ctx.quadruplets = reading
                .optional(&read, "Authentication Quadruplet", |v, r| {
                    r.list(v, |e, r| {
                        let q = r.members(e, QUADRUPLET)?;
                        Ok(Quadruplet {
                            rand: r.member(&q, "RAND", |v, r| r.octet_array(v))?,
                            xres: r.member(&q, "XRES", octets)?,
                            autn: r.member(&q, "AUTN", octets)?,
                            kasme: Key(r.member(&q, "KASME", |v, r| r.octet_array(v))?),
                        })
                    })
                })?
                .unwrap_or_default();
            ctx.quintuplets = reading
                .optional(&read, "Authentication Quintuplet", |v, r| {
                    r.list(v, |e, r| {
                        let q = r.members(e, QUINTUPLET)?;
                        Ok(Quintuplet {
                            rand: r.member(&q, "RAND", |v, r| r.octet_array(v))?,
                            xres: r.member(&q, "XRES", octets)?,
                            ck: Key(r.member(&q, "CK", |v, r| r.octet_array(v))?),
                            ik: Key(r.member(&q, "IK", |v, r| r.octet_array(v))?),
                            autn: r.member(&q, "AUTN", octets)?,
                        })
                    })
                })?
                .unwrap_or_default();
            ctx.drx_parameter =
                reading.optional(&read, "DRX parameter", |v, r| r.octet_array(v))?;
            let nh = reading.optional(&read, "NH", |v, r| r.octet_array::<32>(v))?;
            let ncc = reading.optional(&read, "NCC", |v, r| n(r, v, 255))?;
            ctx.nh = match (nh, ncc) {
                (Some(nh), ncc) => {
                    let octet = ncc.unwrap_or(0) as u8;
                    Some(NextHop {
                        nh: Key(nh),
                        ncc: octet & 0x07,
                        spare: octet >> 3,
                    })
                }
                (None, None) => None,
                (None, Some(_)) => {
                    return Err(
                        reading.refuse(tree::ErrorKind::Value, "expected an NH with the NCC")
                    );
                }
            };
            let pair = |up: &'static str,
                        down: &'static str,
                        reading: &mut Reading|
             -> Result<Option<UeAmbr>, Refused> {
                let up = reading.optional(&read, up, |v, r| n(r, v, u32::MAX.into()))?;
                let down = reading.optional(&read, down, |v, r| n(r, v, u32::MAX.into()))?;
                match (up, down) {
                    (Some(up), Some(down)) => Ok(Some(UeAmbr {
                        uplink: up as u32,
                        downlink: down as u32,
                    })),
                    (None, None) => Ok(None),
                    _ => Err(reading.refuse(
                        tree::ErrorKind::Value,
                        "expected the uplink and the downlink AMBR, found one of them",
                    )),
                }
            };
            ctx.subscribed_ue_ambr = pair(
                "Uplink Subscribed UE AMBR",
                "Downlink Subscribed UE AMBR",
                reading,
            )?;
            ctx.used_ue_ambr = pair("Uplink Used UE AMBR", "Downlink Used UE AMBR", reading)?;
            ctx.ue_network_capability = reading.member(&read, "UE Network Capability", octets)?;
            ctx.ms_network_capability = reading.member(&read, "MS Network Capability", octets)?;
            ctx.mei = reading.member(&read, "Mobile Equipment Identity (MEI)", octets)?;
            ctx.access_restriction = reading
                .optional(&read, "Access restriction data", |v, r| {
                    let f = r.members(v, &AccessRestriction::NAMES)?;
                    let mut octet = 0u8;
                    for (at, name) in AccessRestriction::NAMES.iter().enumerate() {
                        if r.optional(&f, name, |v, r| r.boolean(v))?.unwrap_or(false) {
                            octet |= 0x80 >> at;
                        }
                    }
                    Ok(AccessRestriction::of(octet))
                })?
                .unwrap_or_default();
            ctx.old_security_context =
                reading.optional(&read, "Old EPS Security Context", |v, r| {
                    let o = r.members(v, OLD)?;
                    Ok(OldSecurityContext {
                        rlos: r
                            .optional(&o, "RLOS", |v, r| r.boolean(v))?
                            .unwrap_or(false),
                        ksi_asme: r.member(&o, "old KSIASME", |v, r| n(r, v, 7))? as u8,
                        ncc: r.member(&o, "old NCC", |v, r| n(r, v, 7))? as u8,
                        kasme: Key(r.member(&o, "old KASME", |v, r| r.octet_array(v))?),
                        nh: r.optional(&o, "old NH", |v, r| r.octet_array(v))?.map(Key),
                    })
                })?;
            let mut later = |name| reading.optional(&read, name, octets);
            ctx.later = MmContextLaterFields {
                voice_domain_preference: later("Voice Domain Preference and UE's Usage Setting")?,
                ue_radio_capability_for_paging: later(
                    "UE Radio Capability for Paging information",
                )?,
                extended_access_restriction: later("Extended Access Restriction Data")?,
                ue_additional_security_capability: later("UE additional security capability")?,
                ue_nr_security_capability: later("UE NR security capability")?,
                apn_rate_control_statuses: later("APN Rate Control Statuses")?,
                core_network_restrictions: later("Core Network Restrictions")?,
                ue_radio_capability_id: later("UE Radio Capability ID")?,
                octet_a: None,
            };
            ctx.later.octet_a = reading
                .optional(&read, "Octet a", |v, r| n(r, v, 255))?
                .map(|octet| octet as u8);
            ctx.extra = reading
                .optional(&read, "unknown octets", octets)?
                .unwrap_or_default();
            Ok(ctx)
        }
    }
}
