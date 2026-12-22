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

//! The names that a program needs to build and keep the values of a message, each of the
//! crate: this file names nothing else.

use oxirush_gtpv2c::*;

/// The PLMN of a Serving Network, built and kept.
#[test]
fn a_serving_network_is_built_with_the_names_of_the_crate() {
    struct Kept {
        plmn: Plmn,
    }
    let serving = ServingNetwork {
        value: Plmn([0x02, 0xf8, 0x39]),
        ..Default::default()
    };
    let kept = Kept {
        plmn: serving.value,
    };
    // The PLMN ID IE has a type of its own
    let _: Option<PlmnId> = None;
    assert_eq!(kept.plmn, Plmn([0x02, 0xf8, 0x39]));
    let mut octets = Vec::new();
    serving.encode(&mut octets).unwrap();
    assert_eq!(octets, [0x02, 0xf8, 0x39]);
}

/// A value decoded borrowed and decoded to keep, by `decode_with` with each maker, and
/// by a function generic over the maker.
#[test]
fn a_value_is_decoded_with_either_maker() {
    fn decode<'i, 'a, M: MakeOctets<'i, 'a>>(octets: &'i [u8]) -> Option<IpAddress<'a>> {
        IpAddress::decode_with::<M>(octets)
    }
    let octets = vec![10, 0, 0, 1];
    let borrowed = IpAddress::decode_with::<Borrowing>(&octets).unwrap();
    let kept: OwnedIpAddress = IpAddress::decode_with::<Copying>(&octets).unwrap();
    assert_eq!(borrowed, kept);
    assert_eq!(decode::<Copying>(&octets), Some(kept.clone()));
    drop(octets);
    assert_eq!(kept.octets.0, [10, 0, 0, 1]);
}
