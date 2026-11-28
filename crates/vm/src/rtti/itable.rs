// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/ITable.scala
//   tools/src/main/scala/scala/scalanative/codegen/OpenAddressing.scala
//   tools/src/main/scala/scala/scalanative/codegen/StableHash.scala
//! Itables: open-addressing tables of a class's traits, keyed by a hash of their names, which
//! `Class.isInstance` and `isAssignableFrom` probe.

use crate::Vm;
use crate::class::ClassId;
use crate::heap::{self, Blob};

/// The bits of trait keys `java.lang.Class` reads from flags (`ITable.KeyBits`).
const KEY_BITS: u32 = 24;
/// How far an itable grows past the smallest to find every trait on the first probe.
const MAX_GROWTH: usize = 4;
/// How far it grows to keep every trait in its start slot or the next one.
const MAX_BOUNDED_GROWTH: usize = 64;
/// The bytes of an itable slot: `{trait metadata, methods}`.
const SLOT: usize = 16;

/// An itable: its slots and how lookups index them.
pub struct ITable {
    pub mask: i32,
    pub shift: i32,
    pub slots: usize,
}

/// The 32-bit FNV-1a hash of `value`'s UTF-8 bytes (`StableHash.fnv1a32`).
fn fnv1a32(value: &str) -> i32 {
    value.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) as i32
}

/// The key of trait `mangled` in itables (`StableHash.traitKey`).
pub fn trait_key(mangled: &str) -> i32 {
    fnv1a32(mangled)
}

/// The low 16 bits of the hash of class `mangled` (`StableHash.classKey`).
pub fn class_key(mangled: &str) -> i32 {
    fnv1a32(mangled) & 0xffff
}

/// Places each `(start, value)` in its start slot or the first free one after it, wrapping
/// (`OpenAddressing.place`); returns the slots and each entry's distance from its start.
fn place(size: usize, entries: &[(usize, usize)]) -> (Vec<usize>, Vec<usize>) {
    let mut slots = vec![0; size];
    let distances = entries
        .iter()
        .map(|&(start, value)| {
            let mut pos = start;
            while slots[pos] != 0 {
                pos = (pos + 1) & (size - 1);
            }
            slots[pos] = value;
            (pos + size - start) & (size - 1)
        })
        .collect();
    (slots, distances)
}

/// The slot where the lookup of `key` starts in a table of `size` slots with `shift`.
fn start(key: i32, size: usize, shift: u32) -> usize {
    ((key as u32) >> shift) as usize & (size - 1)
}

/// The size and shift of the itable of traits with `keys` (`ITable.build`): the smallest in
/// which each trait is in its start slot, else in it or the next, else the smallest unshifted.
fn shape(keys: &[i32]) -> (usize, u32) {
    let min = (keys.len() * 2).next_power_of_two();
    let shapes = |growth: usize| {
        std::iter::successors(Some(min), |s| Some(s * 2))
            .take_while(move |&s| s <= min * growth)
            .flat_map(|size| (0..=KEY_BITS - size.trailing_zeros()).map(move |shift| (size, shift)))
    };
    let spread = |size: usize, shift: u32| {
        let entries: Vec<(usize, usize)> = keys.iter().map(|&k| (start(k, size, shift), 1)).collect();
        place(size, &entries).1.into_iter().max().unwrap_or(0)
    };
    shapes(MAX_GROWTH)
        .find(|&(size, shift)| spread(size, shift) == 0)
        .or_else(|| shapes(MAX_BOUNDED_GROWTH).find(|&(size, shift)| spread(size, shift) <= 1))
        .unwrap_or((min, 0))
}

/// Where the traits of an itable go: its mask and shift, and for each slot the index of the
/// trait in it, if any.
pub struct Placement {
    pub mask: i32,
    pub shift: i32,
    pub slots: Vec<Option<usize>>,
}

/// The placement of traits with itable `keys`, in order, in their class's itable
/// (`ITable.build`); a class without traits gets one empty slot.
pub fn placement(keys: &[i32]) -> Placement {
    if keys.is_empty() {
        return Placement { mask: 0, shift: 0, slots: vec![None] };
    }
    let (size, shift) = shape(keys);
    let entries: Vec<(usize, usize)> =
        keys.iter().enumerate().map(|(i, &k)| (start(k, size, shift), i + 1)).collect();
    let (slots, _) = place(size, &entries);
    Placement {
        mask: size as i32 - 1,
        shift: shift as i32,
        slots: slots.into_iter().map(|s| s.checked_sub(1)).collect(),
    }
}

impl Vm {
    /// The itable of class `id` (`ITable.build`); method slots stay null, the VM dispatches
    /// itself.
    pub fn itable(&mut self, id: ClassId) -> ITable {
        let traits = self.all_traits(id);
        if traits.is_empty() {
            return ITable { mask: 0, shift: 0, slots: self.rtti.empty_itable };
        }
        let keys: Vec<i32> =
            traits.iter().map(|&t| trait_key(&self.world.pool.mangle(self.class(t).name))).collect();
        let placed = placement(&keys);
        let addr = self.heap.permanent(SLOT * placed.slots.len(), Blob::Words);
        for (i, slot) in placed.slots.iter().enumerate() {
            if let Some(t) = slot {
                heap::write(addr + SLOT * i, self.class(traits[*t]).rtti);
            }
        }
        ITable { mask: placed.mask, shift: placed.shift, slots: addr }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slot `_Class.classIs` finds trait `i` in, probing from the start slot of its flags' key.
    fn lookup(p: &Placement, keys: &[i32], i: usize) -> Option<usize> {
        let mut pos = ((keys[i] & 0xff_ffff) >> p.shift) & p.mask;
        for _ in 0..=p.mask {
            match p.slots[pos as usize] {
                Some(t) if t == i => return Some(pos as usize),
                None => return None,
                _ => pos = (pos + 1) & p.mask,
            }
        }
        None
    }

    #[test]
    fn traits_whose_keys_agree_in_24_bits_are_found() {
        let names = ["T7K143183", "T7K235055", "T7K614609", "T7K791564"];
        let keys: Vec<i32> = names.iter().map(|n| trait_key(n)).collect();
        assert!(keys.iter().all(|k| k & 0xff_ffff == keys[0] & 0xff_ffff));
        let placed = placement(&keys);
        assert_eq!((placed.mask, placed.shift), (7, 0));
        for i in 0..keys.len() {
            assert!(lookup(&placed, &keys, i).is_some(), "trait {i}");
        }
        let three = placement(&keys[..3]);
        assert_eq!(three.slots.iter().flatten().count(), 3);
    }
}
