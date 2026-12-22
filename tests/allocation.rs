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

use oxirush_gtpv2c::*;

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: the allocations are the system's; the count is of this thread alone.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|allocations| allocations.set(allocations.get() + 1));
        // SAFETY: as the caller of alloc has it.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: as the caller of dealloc has it.
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.with(|allocations| allocations.set(allocations.get() + 1));
        // SAFETY: as the caller of realloc has it.
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// How many allocations `f` makes on this thread.
fn allocations(f: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.with(Cell::get);
    f();
    ALLOCATIONS.with(Cell::get) - before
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
        assert_eq!(encoding, 0, "encode_into of {message}");
        if message.check().is_empty() {
            assert_eq!(
                allocations(|| drop(message.check())),
                0,
                "check of {message}"
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
}
