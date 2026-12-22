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

//! The IE types of Table 8.1-1 and the tables of clause 7. The macros make the types of
//! the crate from them.

use crate::enums::CauseValue;
use crate::ie::RawIe;
use crate::macros::{gtpv2c_ies, gtpv2c_table};
use crate::mm_context::*;
use crate::tft::{EpsBearerLevelTrafficFlowTemplate, Tad};
use crate::uli::Uli;
use crate::values::*;
use crate::values_hand::*;

pub use oxirush_utils::tables::Form;

// The conditions of the IEs that the message itself shows (tests/spec/conditions.tsv).

/// Whether the Cause accepts the request (Table 8.4-1).
pub(crate) fn accepted(cause: &Option<Cause>) -> bool {
    cause
        .as_ref()
        .is_some_and(|cause| (16..=63).contains(&cause.value.value()))
}

/// Whether the Cause is `value`.
fn cause_is(cause: &Option<Cause>, value: CauseValue) -> bool {
    cause.as_ref().is_some_and(|cause| cause.value == value)
}

/// An IE type: its number, its name, its form, its length and its clause.
///
/// # Examples
///
/// ```
/// use oxirush_gtpv2c::{Form, ie_type_info};
///
/// let recovery = ie_type_info(3).unwrap();
/// assert_eq!((recovery.name, recovery.form, recovery.clause), ("Recovery (Restart Counter)", Form::Variable, "8.5"));
/// ```
pub type IeTypeInfo = oxirush_utils::tables::IeTypeInfo<crate::Gtpv2c>;

/// Returns the IE type with this number, or `None` if TS 29.274 has none.
pub fn ie_type_info(ie_type: u16) -> Option<&'static IeTypeInfo> {
    IE_TYPES
        .binary_search_by_key(&ie_type, |info| info.ie_type)
        .ok()
        .map(|at| &IE_TYPES[at])
}

include!("registry_tables.rs");
