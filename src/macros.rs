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

//! The macros of oxirush-utils, for the types of GTPv2-C.

/// The IE types of Table 8.1-1. A line has the number, the name, the form, the fixed length,
/// the clause and the type of the crate.
macro_rules! gtpv2c_ies {
    ($($ies:tt)*) => {
        oxirush_utils::ies! { protocol: crate::Gtpv2c, tree: "tree"; $($ies)* }
    };
}

/// A value of clause 8, from its fields: those that are always present, then flags and the
/// fields that depend on them. Octets of a later release are kept.
macro_rules! gtpv2c_layout {
    ($($value:tt)*) => {
        oxirush_utils::layout! { protocol: crate::Gtpv2c, tree: "tree"; $($value)* }
    };
}

/// A value of flags and small fields. Each has its octet (from 0), its lowest bit (from 1)
/// and its width.
#[allow(unused_macros)]
macro_rules! gtpv2c_bits {
    ($($value:tt)*) => {
        oxirush_utils::bits! { protocol: crate::Gtpv2c, tree: "tree"; $($value)* }
    };
}

/// The messages of Table 6.1-1: the type and the struct of each.
macro_rules! gtpv2c_messages {
    ($($messages:tt)*) => {
        oxirush_utils::messages! {
            protocol: crate::Gtpv2c, tree: "tree";
            $($messages)*
        }
    };
}

/// The struct of a message or a grouped IE, from its table of clause 7. A row is `field:
/// "Name" P TYPE INSTANCE []`. `P` is `M`, `C`, `CO` or `O`, with a `*` for a list.
macro_rules! gtpv2c_table {
    ($($table:tt)*) => {
        oxirush_utils::table! {
            protocol: crate::Gtpv2c, raw: RawIe, tree: "tree";
            $($table)*
        }
    };
}

#[allow(unused_imports)]
pub(crate) use gtpv2c_bits;
pub(crate) use {gtpv2c_ies, gtpv2c_layout, gtpv2c_messages, gtpv2c_table};
