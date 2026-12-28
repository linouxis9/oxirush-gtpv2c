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

//! The IE types, the message types, and the table of the IEs of each message.
//!
//! # Examples
//!
//! The mandatory IEs of a Create Session Request:
//!
//! ```
//! use oxirush_gtpv2c::table::{Presence, message_type_info};
//!
//! let request = message_type_info(32).ok_or("unknown message type")?;
//! let mandatory = request.table.rows.iter().filter(|row| row.roles[0].presence == Presence::Mandatory);
//! let names: Vec<&str> = mandatory.map(|row| row.name).collect();
//! assert_eq!(names[0], "RAT Type");
//! # Ok::<(), &str>(())
//! ```

use crate::macros::gtpv2c_ies;
use crate::mm_context::*;
use crate::registry::*;
use crate::tft::{EpsBearerLevelTrafficFlowTemplate, Tad};
use crate::uli::Uli;
use crate::values::*;
use crate::values_hand::*;

#[doc(hidden)]
pub use oxirush_utils::tables::{AnyInterface as Interfaces, On};
pub use oxirush_utils::tables::{Form, Presence, Repeat};

pub use crate::message::MESSAGE_TYPES;

/// A row of a table: an IE that the message can have, with its type, its instance and its
/// presence.
pub type Row = oxirush_utils::tables::Row<crate::Gtpv2c>;
/// What a row is in the struct of its message.
pub type Role = oxirush_utils::tables::Role<crate::Gtpv2c>;
/// The table of the IEs of a message or a grouped IE.
pub type Table = oxirush_utils::tables::Table<crate::Gtpv2c>;

/// An IE type: its number, its name, its form, its length and its clause.
///
/// # Examples
///
/// ```
/// use oxirush_gtpv2c::table::{Form, ie_type_info};
///
/// let recovery = ie_type_info(3).ok_or("unknown IE type")?;
/// assert_eq!((recovery.name, recovery.form, recovery.clause), ("Recovery (Restart Counter)", Form::Variable, "8.5"));
/// # Ok::<(), &str>(())
/// ```
pub type IeTypeInfo = oxirush_utils::tables::IeTypeInfo<crate::Gtpv2c>;

/// Returns the IE type with this number, or `None` if TS 29.274 has none.
pub fn ie_type_info(ie_type: u16) -> Option<&'static IeTypeInfo> {
    <crate::Gtpv2c as oxirush_utils::tables::Registry>::ie_type_info(ie_type)
}

/// A message type: its number, its name and the table of its IEs.
pub type MessageTypeInfo = oxirush_utils::tables::MessageTypeInfo<crate::Gtpv2c>;

/// Returns the message type with this number, or `None` if TS 29.274 has none.
pub fn message_type_info(message_type: u8) -> Option<&'static MessageTypeInfo> {
    MESSAGE_TYPES
        .iter()
        .find(|info| info.message_type == message_type)
}

include!("ie_types.rs");
