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

/// The struct of an IE that wraps its octets, with its owned form and its codec. The items in
/// braces are for the codec too: `SECRET`, or `check()`.
macro_rules! gtpv2c_wrapper {
    ($(#[$meta:meta])* $ty:ident { $($codec:tt)* }) => {
        $(#[$meta])*
        #[derive(Clone, Default, PartialEq, Eq)]
        pub struct $ty<'a>(pub oxirush_utils::fields::Octets<'a>);

        impl $ty<'_> {
            #[doc = concat!("Copies the borrowed octets and returns the value as `", stringify!($ty), "<'static>`.")]
            #[doc(alias("to_owned", "owned", "keep"))]
            pub fn into_owned(self) -> $ty<'static> {
                $ty(self.0.into_owned())
            }

            /// Its tree is text, which stands for no field.
            pub(crate) const FIELDS: &'static [&'static str] = &[];
            /// Not compared with the specification by `tests/spec.rs`.
            #[doc(hidden)]
            #[cfg(feature = "spec")]
            pub const LAYOUT: Option<&'static oxirush_utils::fields::Layout> = None;
        }

        impl oxirush_utils::fields::IntoOwned for $ty<'_> {
            type Owned = $ty<'static>;
            fn into_owned(self) -> $ty<'static> {
                $ty(self.0.into_owned())
            }
        }

        oxirush_utils::fields::__pastey::paste! {
            #[doc = concat!("[`", stringify!($ty), "`] with octets of its own, for a struct that keeps it.")]
            pub type [<Owned $ty>] = $ty<'static>;
        }

        oxirush_utils::reads_itself!($ty<'a>);

        impl<'a> crate::ie::Codec<'a> for $ty<'a> {
            type P = crate::Gtpv2c;
            $($codec)*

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
        }
    };
}

/// An IE whose value is octets for this crate: `Type "Name" "clause";`. With `, secret`,
/// `Debug` and the errors of a tree show the number of octets only.
macro_rules! gtpv2c_octets {
    ($($(#[$meta:meta])* $ty:ident $name:literal $clause:literal $(, $secret:ident)?;)*) => {$(
        crate::macros::gtpv2c_wrapper! {
            $(#[$meta])*
            $ty { const SECRET: bool = Self::SECRET; }
        }

        impl<'a> $ty<'a> {
            /// Creates the IE from its octets.
            pub fn new(octets: impl Into<oxirush_utils::fields::Octets<'a>>) -> Self {
                Self(octets.into())
            }

            const SECRET: bool = {
                let secret: &[&str] = &[$(stringify!($secret))?];
                secret.len() == 1
            };
            /// Its tree is text.
            pub(crate) const MEMBERS: &'static [&'static str] = &[];
            /// What its tree takes.
            #[cfg(feature = "tree")]
            pub(crate) const TAKES: &'static oxirush_utils::tree::Takes = &oxirush_utils::tree::Takes::Octets(None);
        }

        impl<'a> From<oxirush_utils::fields::Octets<'a>> for $ty<'a> {
            fn from(octets: oxirush_utils::fields::Octets<'a>) -> Self {
                Self(octets)
            }
        }

        impl<'a> From<&'a [u8]> for $ty<'a> {
            fn from(octets: &'a [u8]) -> Self {
                Self(octets.into())
            }
        }

        impl From<alloc::vec::Vec<u8>> for $ty<'_> {
            fn from(octets: alloc::vec::Vec<u8>) -> Self {
                Self(octets.into())
            }
        }

        impl core::fmt::Debug for $ty<'_> {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                match Self::SECRET {
                    true => write!(f, concat!(stringify!($ty), "({} octets)"), self.0.len()),
                    false => f.debug_tuple(stringify!($ty)).field(&self.0).finish(),
                }
            }
        }

        #[cfg(feature = "tree")]
        impl oxirush_utils::tree::Tree for $ty<'_> {
            const NAME: &'static str = $name;
            fn to_tree(&self) -> oxirush_utils::tree::Value {
                oxirush_utils::tree::octets(&self.0)
            }
            fn from_tree(
                value: &oxirush_utils::tree::Value,
                reading: &mut oxirush_utils::tree::Reading,
            ) -> Result<Self, oxirush_utils::tree::Refused> {
                let octets = reading.secret_if(Self::SECRET, |reading| reading.octets(value))?;
                Ok(Self(octets.into()))
            }
        }
    )*};
}

#[allow(unused_imports)]
pub(crate) use gtpv2c_bits;
pub(crate) use {
    gtpv2c_ies, gtpv2c_layout, gtpv2c_messages, gtpv2c_octets, gtpv2c_table, gtpv2c_wrapper,
};
