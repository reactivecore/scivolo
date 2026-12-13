use super::{Collector, HEAP_CAP, LARGE};
use crate::heap::{Heap, LiveObject, write};

/// Checks that `live_objects` lists the small and the large objects a root reaches, directly or
/// through another object, with their sizes, and no object nothing reaches.
#[test]
fn live_objects_are_the_reachable_ones() {
    let mut gc = Collector::new(|_| None).expect("a heap");
    gc.set_cap(HEAP_CAP);
    let root = Box::new([0u64; 1]);
    let cell = root.as_ptr() as usize;
    gc.add_roots(cell, cell + size_of::<u64>());
    let mut heap = Heap { cur: 0, end: 0, allocated: 0, region: None, gc };

    let rtti = 0x1000;
    let first = heap.object(rtti, 32);
    let dead = heap.object(rtti, 16);
    let second = heap.object(rtti, 48);
    let large = heap.object(rtti, 2 * LARGE);
    heap.object(rtti, 2 * LARGE);
    write(first + 8, second as u64);
    write(second + 8, large as u64);
    write(cell, first as u64);

    let sizes = [(first, 32), (second, 48), (large, 2 * LARGE)];
    let expected = sizes.map(|(addr, size)| LiveObject { addr, size });
    assert_eq!(heap.live_objects(), expected);
    assert!(!heap.live_objects().iter().any(|o| o.addr == dead));

    write(cell, 0u64);
    assert_eq!(heap.live_objects(), []);
}
