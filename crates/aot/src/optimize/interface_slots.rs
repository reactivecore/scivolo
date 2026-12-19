//! A slot for each method called through an interface, such that no class has two methods in one
//! slot: a call reads its method from the table of the receiver's class without a search.

use crate::classes::{ClassId, Classes};
use crate::reach::Reach;
use nir::{GlobalId, StrId};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Reverse;

/// The slots of one program's interface methods.
#[derive(Default)]
pub struct InterfaceSlots(FxHashMap<StrId, Slot>);

struct Slot {
    index: u32,
    /// The types the method is called on, whose classes have it in this slot.
    receivers: FxHashSet<GlobalId>,
}

/// A set of allocated classes by their positions.
#[derive(Clone)]
struct Positions(Vec<u64>);

impl Positions {
    fn empty(len: usize) -> Self {
        Positions(vec![0; len.div_ceil(64)])
    }

    fn insert(&mut self, at: u32) {
        self.0[at as usize / 64] |= 1 << (at % 64);
    }

    fn len(&self) -> u32 {
        self.0.iter().map(|w| w.count_ones()).sum()
    }

    fn overlaps(&self, other: &Positions) -> bool {
        self.0.iter().zip(&other.0).any(|(a, b)| a & b != 0)
    }

    fn extend(&mut self, other: &Positions) {
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| *a |= b);
    }
}

impl InterfaceSlots {
    /// Gives each interface method `reach` calls the first slot that is free in all classes it can
    /// be called on, the methods of most classes first.
    pub fn assign(reach: &Reach) -> Self {
        let mut methods: Vec<(StrId, Positions)> = Vec::new();
        for (&sig, receivers) in &reach.icalls {
            let mut classes = Positions::empty(reach.allocated.len());
            for &receiver in receivers {
                reach.instances(receiver).iter().for_each(|&at| classes.insert(at));
            }
            methods.push((sig, classes));
        }
        methods.sort_by_key(|(sig, classes)| (Reverse(classes.len()), sig.0));

        let mut taken: Vec<Positions> = Vec::new();
        let mut slots = FxHashMap::default();
        for (sig, classes) in methods {
            let free = taken.iter().position(|t| !t.overlaps(&classes));
            let index = free.unwrap_or_else(|| {
                taken.push(Positions::empty(reach.allocated.len()));
                taken.len() - 1
            });
            taken[index].extend(&classes);
            let receivers = reach.icalls[&sig].iter().map(|&cls| reach.classes.get(cls).name).collect();
            slots.insert(sig, Slot { index: index as u32, receivers });
        }
        InterfaceSlots(slots)
    }

    /// The slot of method `sig` called on a receiver of type `cls`; `None` if the classes of `cls`
    /// may have another method there.
    pub fn slot(&self, classes: &Classes, cls: ClassId, sig: StrId) -> Option<u32> {
        let slot = self.0.get(&sig)?;
        let mut types = classes.get(cls).ancestors.iter();
        types.any(|&t| slot.receivers.contains(&classes.get(t).name)).then_some(slot.index)
    }

    /// The slot `slot` has given for a call of `sig`.
    pub fn index(&self, sig: StrId) -> u32 {
        self.0[&sig].index
    }
}
