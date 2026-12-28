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

//! The messages and the grouped IEs, which a macro makes from the tables of clause 7.

use crate::enums::{CauseValue, InterfaceType};
use crate::ie::RawIe;
use crate::macros::gtpv2c_table;
use crate::mm_context::*;
use crate::tft::{EpsBearerLevelTrafficFlowTemplate, Tad};
use crate::uli::Uli;
use crate::values::*;
use crate::values_hand::*;

// The conditions of the IEs that the message itself shows (tests/spec/conditions.tsv).

/// These conditions name "Request accepted" (16) specifically.
pub(crate) fn accepted(cause: &Option<Cause>) -> bool {
    cause_is(cause, CauseValue::RequestAccepted)
}

/// Whether the Cause is `value`.
fn cause_is(cause: &Option<Cause>, value: CauseValue) -> bool {
    cause.as_ref().is_some_and(|cause| cause.value == value)
}

fn relocation_sender(request: &ForwardRelocationRequest<'_>) -> Option<InterfaceType> {
    request
        .sender_f_teid_for_control_plane
        .as_ref()
        .map(|sender| sender.interface_type)
}

fn mme_or_amf_sender(request: &ForwardRelocationRequest<'_>) -> bool {
    matches!(
        relocation_sender(request),
        Some(InterfaceType::S10N26MmeGtpC | InterfaceType::S3MmeGtpC | InterfaceType::N26AmfGtpC)
    )
}

fn mme_or_s3_sgsn(request: &ForwardRelocationRequest<'_>) -> bool {
    matches!(
        relocation_sender(request),
        Some(InterfaceType::S10N26MmeGtpC | InterfaceType::S3MmeGtpC | InterfaceType::S3SgsnGtpC)
    )
}

// A 5G SRVCC handover from an AMF can omit the PDNs. S16 without
// active PDP contexts and transfers with only SCEF connections need
// information about the procedure and the participating nodes.
fn eps_pdn_required(request: &ForwardRelocationRequest<'_>) -> bool {
    mme_or_s3_sgsn(request) && request.mme_sgsn_ue_scef_pdn_connections.is_empty()
}

fn sgw_name_required(request: &ForwardRelocationRequest<'_>) -> bool {
    mme_or_s3_sgsn(request)
        || (relocation_sender(request) == Some(InterfaceType::S16SgsnGtpC)
            && !request.mme_sgsn_amf_ue_eps_pdn_connections.is_empty())
}

fn sgw_control_required(request: &ForwardRelocationRequest<'_>) -> bool {
    sgw_name_required(request) || relocation_sender(request) == Some(InterfaceType::N26AmfGtpC)
}

// A rejection already excludes these fields under §6.1.1.
pub(crate) fn old_amf(response: &ContextResponse<'_>) -> bool {
    !response
        .cause
        .as_ref()
        .is_some_and(|cause| cause.value.rejects())
        && response
            .sender_f_teid_for_control_plane
            .as_ref()
            .is_some_and(|sender| sender.interface_type == InterfaceType::N26AmfGtpC)
}

include!("registry_tables.rs");
