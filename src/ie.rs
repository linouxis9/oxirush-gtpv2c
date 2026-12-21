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

//! The information element of TS 29.274 §8.2.1, the IEs that a typed scope keeps as
//! octets, and the order of a scope on the wire.

use alloc::vec::Vec;

use crate::Error;
use oxirush_utils::fields::{MakeOctets, Octets};

pub use oxirush_utils::tables::{Codec, IeFault, IeType};

/// An IE that a scope keeps as its octets, in its place: one whose type and instance the
/// table of the scope does not have (§7.7.9), or that no release has, one whose octet 4 has
/// spare bits that are set, one of a null length, one whose value does not decode as its
/// type, and one that repeats an IE that the table has once (§7.7.10). `Debug` does not
/// print the octets of a key.
#[derive(Clone, PartialEq, Eq)]
pub struct RawIe<'a> {
    /// The IE type.
    pub ie_type: u16,
    /// Octet 4 of the IE: the instance in bits 4 to 1, and the spare bits 8 to 5.
    pub instance: u8,
    /// A Length to write in place of the one of the octets: a false length, which a test
    /// sends on purpose. A decoded IE never has one.
    pub length: Option<u16>,
    /// The content after the first four octets.
    pub octets: Octets<'a>,
}

impl oxirush_utils::fields::IntoOwned for RawIe<'_> {
    type Owned = RawIe<'static>;
    fn into_owned(self) -> RawIe<'static> {
        RawIe {
            ie_type: self.ie_type,
            instance: self.instance,
            length: self.length,
            octets: self.octets.into_owned(),
        }
    }
}

/// `RawIe` that borrows nothing; see `into_owned`.
pub type OwnedRawIe = RawIe<'static>;

/// Whether an IE of `ie_type` can hold a key or a password: an MM Context (types 103 to
/// 108), an F-Container (118), a PCO (78), an APCO (163), an ePCO (197), a Complete Request
/// Message (116), or a grouped IE that a table gives one, at any depth.
pub(crate) fn holds_secret(ie_type: u16) -> bool {
    if matches!(ie_type, 78 | 103..=108 | 116 | 118 | 163 | 197) {
        return true;
    }
    let Some(info) = crate::registry::ie_type_info(ie_type) else {
        return false;
    };
    let mut rows = info.tables.iter().flat_map(|table| table.rows.iter());
    rows.any(|row| row.ie_type.0 != ie_type && holds_secret(row.ie_type.0))
}

impl core::fmt::Debug for RawIe<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        let mut debug = f.debug_struct("RawIe");
        debug
            .field("ie_type", &self.ie_type)
            .field("instance", &self.instance)
            .field("length", &self.length);
        match holds_secret(self.ie_type) {
            true => debug.field("octets", &format_args!("{} octets", self.octets.len())),
            false => debug.field("octets", &self.octets),
        };
        debug.finish()
    }
}

impl<'a> RawIe<'a> {
    /// The IE of `ie_type` and `instance` whose content is `octets`, whatever they are:
    /// none for an IE of a null length.
    pub fn new(ie_type: u16, instance: u8, octets: impl Into<Octets<'a>>) -> Self {
        Self {
            ie_type,
            instance,
            length: None,
            octets: octets.into(),
        }
    }

    /// The same IE, which borrows nothing and is kept as long as it is needed: a
    /// `RawIe<'static>`, which is the type to write in a struct. What the IE borrowed from
    /// the octets that it was decoded from is copied.
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> RawIe<'static> {
        oxirush_utils::fields::IntoOwned::into_owned(self)
    }

    /// Whether the IE has a null length.
    pub fn is_null(&self) -> bool {
        self.octets.is_empty()
    }
}

/// An entry of the `order` of a scope, the order of the wire, which a decoded message keeps
/// when its IEs are not in the order of their tables, so that it encodes back byte for
/// byte: the next value of a field of an IE type, or the next IE of the scope's `raw`.
pub type Placed = oxirush_utils::tables::Placed<(u16, u8)>;

/// What the tables of oxirush-utils keep of an IE as octets.
impl<'a> oxirush_utils::tables::Raw<'a> for RawIe<'a> {
    type Key = (u16, u8);
    type Error = Error;

    fn new_with<'i, M: MakeOctets<'i, 'a>>(
        (ie_type, instance): (u16, u8),
        content: &'i [u8],
    ) -> Self {
        Self {
            ie_type,
            instance,
            length: None,
            octets: M::octets(content),
        }
    }

    #[inline]
    fn key(&self) -> (u16, u8) {
        (self.ie_type, self.instance)
    }

    #[inline]
    fn content(&self) -> &[u8] {
        &self.octets
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let start = out.len();
        out.resize(start + 4, 0);
        out.extend_from_slice(&self.octets);
        let ie = &mut out[start..];
        match self.length {
            Some(length) => {
                ie[1..3].copy_from_slice(&length.to_be_bytes());
                (ie[0], ie[3]) = (octet_of(self.ie_type)?, self.instance);
                Ok(())
            }
            None => write_header(self.key(), ie),
        }
    }

    #[inline]
    fn encoded_len(&self) -> usize {
        4 + self.octets.len()
    }

    /// Whether its Length is that of its content: one that is not does not frame, nor do
    /// the IEs after it (§7.7.7).
    #[inline]
    fn has_true_length(&self) -> bool {
        self.length
            .is_none_or(|length| usize::from(length) == self.octets.len())
    }

    #[inline]
    fn correct_length(&mut self) {
        self.length = None;
    }
}

/// A type that octet 1 cannot say is refused: one of 256 and more goes after type 254
/// (§8.2.1A), which a scope keeps as octets.
fn octet_of(ie_type: u16) -> Result<u8, Error> {
    u8::try_from(ie_type).map_err(|_| Error::HeaderField {
        field: "IE Type",
        value: ie_type.into(),
    })
}

/// Write the type, the Length and the octet 4 of an IE into its first four octets.
#[inline]
pub(crate) fn write_header((ie_type, instance): (u16, u8), ie: &mut [u8]) -> Result<(), Error> {
    let content = ie.len() - 4;
    ie[0] = octet_of(ie_type)?;
    let length = u16::try_from(content).map_err(|_| Error::TooLong {
        ie_type,
        length: content,
    })?;
    ie[1..3].copy_from_slice(&length.to_be_bytes());
    ie[3] = instance;
    Ok(())
}
