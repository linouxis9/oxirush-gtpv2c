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

//! An IE as octets, and the header of an IE (§8.2.1).

use alloc::vec::Vec;

use crate::Error;
use oxirush_utils::fields::{MakeOctets, Octets};

pub use oxirush_utils::tables::{Codec, IeFault, IeType};

/// An IE that is kept as octets.
///
/// A decoded message keeps an IE this way in these cases:
///
/// - its type or its instance is not in the table of the message;
/// - it is repeated;
/// - it does not decode, or its length is 0;
/// - its spare bits are set.
///
/// `Debug` does not print the octets of an IE that can hold a key or a password.
#[derive(Clone, PartialEq, Eq)]
pub struct RawIe<'a> {
    /// The IE type.
    pub ie_type: u16,
    /// Octet 4 of the IE: the instance in bits 4 to 1, and spare bits.
    pub instance: u8,
    /// A false Length to encode, for tests. A decoded IE has `None`.
    pub length: Option<u16>,
    /// The content of the IE, without its header.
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

/// A [`RawIe`] that owns its octets, for a struct that keeps it.
pub type OwnedRawIe = RawIe<'static>;

/// Whether an IE of this type can hold a key or a password: an MM Context (types 103 to
/// 108), an F-Container (118), a PCO (78, 163 and 197), a Complete Request Message (116), or
/// a grouped IE that can contain one.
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
    /// Creates an IE from its type, its instance and its content.
    pub fn new(ie_type: u16, instance: u8, octets: impl Into<Octets<'a>>) -> Self {
        Self {
            ie_type,
            instance,
            length: None,
            octets: octets.into(),
        }
    }

    /// Copies the borrowed octets and returns an [`OwnedRawIe`].
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> RawIe<'static> {
        oxirush_utils::fields::IntoOwned::into_owned(self)
    }

    /// Returns whether the content is empty.
    pub fn is_null(&self) -> bool {
        self.octets.is_empty()
    }
}

/// The place of an IE in the order of a message.
///
/// A decoded message keeps the order of its IEs in `order` if it is not the order of the
/// table.
pub type Placed = oxirush_utils::tables::Placed<(u16, u8)>;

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

/// Octet 1 of an IE. A type of 256 or more has another encoding, after type 254 (§8.2.1A).
fn octet_of(ie_type: u16) -> Result<u8, Error> {
    u8::try_from(ie_type).map_err(|_| Error::HeaderField {
        field: "IE Type",
        value: ie_type.into(),
    })
}

/// Writes the four octets of the header of an IE.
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
