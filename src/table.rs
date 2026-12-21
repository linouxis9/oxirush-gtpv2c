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

//! The tables of clause 7: the IEs that a message or a grouped IE can have.

pub use oxirush_utils::tables::{AnyInterface as Interfaces, On, Presence, Repeat};

/// A row of a table: an IE that the message can have, with its type, its instance and its
/// presence.
pub type Row = oxirush_utils::tables::Row<crate::Gtpv2c>;
/// What a row is in the struct of its message.
pub type Role = oxirush_utils::tables::Role<crate::Gtpv2c>;
/// The table of the IEs of a message or a grouped IE.
pub type Table = oxirush_utils::tables::Table<crate::Gtpv2c>;
