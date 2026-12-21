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

//! The tables of clause 7: for a message or a grouped IE, the IEs that it can have, each
//! by its IE type and instance, with its presence and how many times it may be there;
//! and what a typed scope does with them, which oxirush-utils writes for every table.

pub use oxirush_utils::tables::{AnyInterface as Interfaces, On, Presence, Repeat};

/// One row of a table of clause 7: an IE that the scope can have, by its IE type and
/// instance, a field of the scope.
pub type Row = oxirush_utils::tables::Row<crate::Gtpv2c>;
/// A row of a table, as the field of a scope has it.
pub type Role = oxirush_utils::tables::Role<crate::Gtpv2c>;
/// A table of clause 7: of a message, or of the content of a grouped IE in one place.
pub type Table = oxirush_utils::tables::Table<crate::Gtpv2c>;
