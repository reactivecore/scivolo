//! The pairs of allocated class and called method whose target dispatch looks up: only those
//! whose class or an ancestor has a member of the method's signature, or for a proxy signature
//! a public method of it.

use crate::R;
use crate::classes::{ClassId, Classes};
use crate::proxies::is_proxy;
use nir::{Global, GlobalId, StrId};
use rustc_hash::{FxHashMap, FxHashSet};
use vm::World;

/// The allocated classes and called signatures paired so far, and an index from signatures to
/// the classes and traits that have them.
#[derive(Default)]
pub struct Dispatched {
    /// How many classes of `Reach::allocated` were paired, and those classes.
    classes: usize,
    paired: FxHashSet<ClassId>,
    /// The targets of the pairs found, as `record` gave them.
    targets: FxHashMap<(ClassId, StrId), GlobalId>,
    /// The called signatures, in the order they were first paired.
    sigs: Vec<StrId>,
    seen: FxHashSet<StrId>,
    /// The positions in `sigs` of the method signatures, and of the proxy signatures by text.
    method_pos: FxHashMap<StrId, u32>,
    proxy_pos: FxHashMap<Box<str>, u32>,
    /// The member signatures and proxy signatures of each class and trait indexed.
    owners: FxHashMap<ClassId, Members>,
    /// The classes and traits with a member of each signature, and with a public method of each
    /// proxy signature.
    by_method: FxHashMap<StrId, Vec<ClassId>>,
    by_proxy: FxHashMap<Box<str>, Vec<ClassId>>,
    /// The positions in `Reach::allocated` of the paired classes that are or extend each class.
    descendants: FxHashMap<ClassId, Vec<u32>>,
}

#[derive(Default)]
struct Members {
    sigs: Vec<StrId>,
    proxies: Vec<Box<str>>,
}

/// An allocated class and a signature called on it.
pub struct Pair {
    pub cls: ClassId,
    pub sig: StrId,
}

impl Dispatched {
    /// Determines whether classes were allocated or methods `called` since the last `pairs`.
    pub fn pending(&self, allocated: usize, mut called: impl Iterator<Item = StrId>) -> bool {
        self.classes < allocated || called.any(|s| !self.seen.contains(&s))
    }

    /// Counts the called signatures paired so far.
    pub fn called(&self) -> usize {
        self.sigs.len()
    }

    /// The positions in `Reach::allocated` of the paired classes that are or extend `cls`.
    pub fn descendants(&self, cls: ClassId) -> &[u32] {
        self.descendants.get(&cls).map_or(&[], Vec::as_slice)
    }

    /// Records `target` as the target of a pair `pairs` found.
    pub fn record(&mut self, pair: &Pair, target: GlobalId) {
        self.targets.insert((pair.cls, pair.sig), target);
    }

    /// Looks up the target of a call of `sig` on `cls` that `record` has, `Some(None)` for none;
    /// `None` if `cls` and `sig` were not paired.
    pub fn known(&self, cls: ClassId, sig: StrId) -> Option<Option<GlobalId>> {
        let paired = self.paired.contains(&cls) && self.seen.contains(&sig);
        paired.then(|| self.targets.get(&(cls, sig)).copied())
    }

    /// Finds the pairs of class in `allocated` and signature in `called` not found before, of
    /// which the class or an ancestor has a member of the signature, or for a proxy signature a
    /// public method it proxies; ordered by class position, then by signature in call order.
    /// Every other pair has no target.
    pub fn pairs(
        &mut self,
        world: &mut World,
        classes: &Classes,
        allocated: &[ClassId],
        called: impl Iterator<Item = StrId>,
    ) -> R<Vec<Pair>> {
        let old_sigs = self.sigs.len();
        for sig in called {
            self.call(world, sig);
        }

        let mut pairs = Vec::new();
        for (i, &cls) in allocated.iter().enumerate().skip(self.classes) {
            self.paired.insert(cls);
            for &owner in &classes.get(cls).ancestors {
                self.index(world, classes, owner)?;
                self.descendants.entry(owner).or_default().push(i as u32);
                pairs.extend(self.old_sigs_of(owner, old_sigs).map(|k| (i as u32, k)));
            }
        }
        self.classes = allocated.len();

        for k in old_sigs..self.sigs.len() {
            let sig = self.sigs[k];
            let owners = match is_proxy(world.pool.str(sig)) {
                true => self.by_proxy.get(world.pool.str(sig)),
                false => self.by_method.get(&sig),
            };
            for owner in owners.into_iter().flatten() {
                let classes = self.descendants.get(owner).into_iter().flatten();
                pairs.extend(classes.map(|&i| (i, k as u32)));
            }
        }

        pairs.sort_unstable();
        pairs.dedup();
        Ok(pairs
            .into_iter()
            .map(|(i, k)| Pair { cls: allocated[i as usize], sig: self.sigs[k as usize] })
            .collect())
    }

    /// Adds `sig` to the called signatures unless it is one.
    fn call(&mut self, world: &World, sig: StrId) {
        if !self.seen.insert(sig) {
            return;
        }
        let pos = self.sigs.len() as u32;
        self.sigs.push(sig);
        let text = world.pool.str(sig);
        match is_proxy(text) {
            true => _ = self.proxy_pos.insert(text.into(), pos),
            false => _ = self.method_pos.insert(sig, pos),
        }
    }

    /// The positions of the signatures before `old_sigs` that `owner` has.
    fn old_sigs_of(&self, owner: ClassId, old_sigs: usize) -> impl Iterator<Item = u32> + '_ {
        let members = &self.owners[&owner];
        let methods = members.sigs.iter().filter_map(|s| self.method_pos.get(s));
        let proxies = members.proxies.iter().filter_map(|p| self.proxy_pos.get(p));
        methods.chain(proxies).copied().filter(move |&k| (k as usize) < old_sigs)
    }

    /// Indexes the members of class or trait `owner` on first use, with the proxy signatures
    /// `vm::proxied` finds them by.
    fn index(&mut self, world: &mut World, classes: &Classes, owner: ClassId) -> R<()> {
        if self.owners.contains_key(&owner) {
            return Ok(());
        }
        let name = classes.get(owner).name;
        let mut members = Members::default();
        for g in world.members(name).map_err(|e| e.to_string())?.to_vec() {
            let Global::Member(_, sig) = *world.pool.global(g) else { continue };
            members.sigs.push(sig);
            self.by_method.entry(sig).or_default().push(owner);
            if let Some(proxy) = vm::proxy_signature(world.pool.str(sig)) {
                let proxy: Box<str> = proxy.into();
                self.by_proxy.entry(proxy.clone()).or_default().push(owner);
                members.proxies.push(proxy);
            }
        }
        self.owners.insert(owner, members);
        Ok(())
    }
}
