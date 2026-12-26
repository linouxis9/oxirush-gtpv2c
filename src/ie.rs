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

pub use oxirush_utils::tables::{Codec, IeType};

/// The error of octets that are not a list of IEs. The key of an IE is its type and its
/// instance.
pub type IeFault = oxirush_utils::tables::IeFault<(u16, u8)>;

/// An IE that is kept as octets.
///
/// A decoded message keeps an IE this way in these cases:
///
/// - its type or its instance is not in the table of the message;
/// - it is repeated;
/// - it does not decode, or its length is 0;
/// - it is a Private Extension.
///
/// `Debug` prints the number of octets, not the octets, of an IE that can hold a key or a
/// password, and of an unknown IE.
#[derive(Clone, PartialEq, Eq)]
pub struct RawIe<'a> {
    /// The one-octet IE type.
    ///
    /// For an extended type, set this to 254. Put the two big-endian
    /// extension octets at the start of [`octets`](Self::octets) (§8.2.1A).
    /// Encoding a number above 255 here returns [`Error::HeaderField`].
    pub ie_type: u16,
    /// The instance.
    pub instance: u8,
    /// The spare bits beside the instance.
    pub spare: u8,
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
            spare: self.spare,
            length: self.length,
            octets: self.octets.into_owned(),
        }
    }
}

/// A [`RawIe`] that owns its octets, for a struct that keeps it.
pub type OwnedRawIe = RawIe<'static>;

/// Whether an IE of this type can hold a key or a password. Nobody knows what an unknown one
/// holds: IE type 54 has the keys of an SRVCC request (TS 29.280, 6.5).
pub(crate) fn can_hold_secret(ie_type: u16) -> bool {
    crate::table::ie_type_info(ie_type).is_none()
        || oxirush_utils::tables::holds_secret::<crate::Gtpv2c>(ie_type)
}

impl core::fmt::Debug for RawIe<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        let mut debug = f.debug_struct("RawIe");
        debug
            .field("ie_type", &self.ie_type)
            .field("instance", &self.instance)
            .field("spare", &self.spare)
            .field("length", &self.length);
        match can_hold_secret(self.ie_type) {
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
            spare: 0,
            length: None,
            octets: octets.into(),
        }
    }

    /// Copies the borrowed octets and returns an [`OwnedRawIe`].
    #[doc(alias("to_owned", "owned", "keep"))]
    pub fn into_owned(self) -> RawIe<'static> {
        oxirush_utils::fields::IntoOwned::into_owned(self)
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

    fn new_with<'i, M: MakeOctets<'i, 'a>>((ie_type, octet): (u16, u8), content: &'i [u8]) -> Self {
        Self {
            ie_type,
            instance: octet & 0x0f,
            spare: octet >> 4,
            length: None,
            octets: M::octets(content),
        }
    }

    #[inline]
    fn key(&self) -> (u16, u8) {
        (self.ie_type, self.instance)
    }

    #[inline]
    fn header_key(&self) -> (u16, u8) {
        (self.ie_type, self.spare << 4 | self.instance)
    }

    #[inline]
    fn content(&self) -> &[u8] {
        &self.octets
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        for (field, value) in [("Instance", self.instance), ("Spare", self.spare)] {
            if value > 0x0f {
                let value = value.into();
                return Err(Error::HeaderField { field, value });
            }
        }
        let (ie_type, octet) = self.header_key();
        let start = out.len();
        out.resize(start + 4, 0);
        out.extend_from_slice(&self.octets);
        let ie = &mut out[start..];
        match self.length {
            Some(length) => {
                ie[1..3].copy_from_slice(&length.to_be_bytes());
                (ie[0], ie[3]) = (octet_of(ie_type)?, octet);
                Ok(())
            }
            None => write_header((ie_type, octet), ie),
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
pub(crate) fn write_header((ie_type, octet): (u16, u8), ie: &mut [u8]) -> Result<(), Error> {
    let content = ie.len() - 4;
    ie[0] = octet_of(ie_type)?;
    let length = u16::try_from(content).map_err(|_| Error::TooLong {
        ie_type,
        length: content,
    })?;
    ie[1..3].copy_from_slice(&length.to_be_bytes());
    ie[3] = octet;
    Ok(())
}
