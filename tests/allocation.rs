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

//! What the messages of tests/captures/messages.tsv allocate, counted by an allocator of this
//! test alone: `encode_into` with a buffer that has room, and `check` of a message without a
//! deviation, allocate nothing.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use oxirush_gtpv2c::identity::Rates;
use oxirush_gtpv2c::*;

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

fn count(size: usize) {
    ALLOCATIONS.with(|allocations| {
        let (calls, bytes) = allocations.get();
        allocations.set((calls + 1, bytes + size));
    });
}

// SAFETY: the allocations are the system's; the count is of this thread alone.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: as the caller of alloc has it.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: as the caller of dealloc has it.
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size);
        // SAFETY: as the caller of realloc has it.
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Allocation count and bytes requested on this thread.
fn allocations(f: impl FnOnce()) -> (usize, usize) {
    let before = ALLOCATIONS.with(Cell::get);
    f();
    let after = ALLOCATIONS.with(Cell::get);
    (after.0 - before.0, after.1 - before.1)
}

#[test]
fn encoding_and_checking_allocate_nothing() {
    let mut buffer = Vec::with_capacity(4096);
    let mut checked = 0;
    let captures = include_str!("captures/messages.tsv");
    for line in captures.lines().filter(|line| !line.starts_with('#')) {
        let cells: Vec<&str> = line.split('\t').collect();
        let octets = hex::decode(cells[5]).expect("hex");
        let message = Message::decode(&octets).unwrap();
        buffer.clear();
        let encoding = allocations(|| message.encode_into(&mut buffer).unwrap());
        assert_eq!(encoding, (0, 0), "encode_into of {message}");
        if message.check().is_empty() {
            assert_eq!(
                allocations(|| drop(message.check())),
                (0, 0),
                "check of {message}"
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn checking_and_writing_an_eps_context_use_no_temporary_buffer() {
    type Eps = OwnedMmContextEpsSecurityContextQuadrupletsAndQuintuplets;
    let full = Eps {
        quadruplets: vec![Quadruplet::default(); 5],
        drx_parameter: Some([0; 2]),
        nh: Some(NextHop::default()),
        subscribed_ue_ambr: Some(UeAmbr::default()),
        used_ue_ambr: Some(UeAmbr::default()),
        old_security_context: Some(OldSecurityContext::default()),
        later: MmContextLaterFields {
            octet_a: Some(0),
            ..Default::default()
        },
        ..Default::default()
    };
    for context in [Eps::default(), full] {
        let sender = FTeid::ipv4(InterfaceType::S10N26MmeGtpC, 1, [10, 0, 0, 1].into());
        let pdn = PdnConnectionInForwardRelocationRequest::new(
            Apn::new("internet.mnc093.mcc208.gprs").unwrap(),
            5,
            FTeid::ipv4(InterfaceType::S5S8PgwGtpC, 3, [192, 0, 2, 3].into()),
            Ambr::new(Rates {
                uplink: 1000,
                downlink: 2000,
            })
            .unwrap(),
        );
        let request = ForwardRelocationRequest::new(sender)
            .with_mme_sgsn_amf_ue_eps_pdn_connections(pdn)
            .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(FTeid::ipv4(
                InterfaceType::S11S4SgwGtpC,
                2,
                [10, 0, 0, 2].into(),
            ))
            .with_sgw_node_name(Fqdn::new("sgw.example").unwrap())
            .with_s1_ap_cause(FCause::new([0, 0]))
            .with_mme_sgsn_amf_ue_mm_context_eps(context);
        let wire = Message::tunnel(0, 1, request).encode().unwrap();
        let message = Message::decode(&wire).unwrap();
        assert!(message.check().is_empty());
        let mut buffer = Vec::with_capacity(wire.len());
        let check = allocations(|| drop(message.check()));
        let fresh = allocations(|| drop(message.encode().unwrap()));
        let reused = allocations(|| message.encode_into(&mut buffer).unwrap());
        assert!(buffer == wire);
        assert_eq!((check, fresh, reused), ((0, 0), (1, wire.len()), (0, 0)));
    }
}
