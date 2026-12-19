//! The methods that calls through vtables, itables, interface slots and reflective proxies reach.

use super::Reach;
use crate::R;
use crate::classes::ClassId;
use crate::proxies;
use nir::{GlobalId, StrId};

impl Reach<'_> {
    /// Whether classes were allocated or methods called since the last `dispatch_targets`.
    pub fn undispatched(&self) -> bool {
        self.dispatched.pending(self.allocated.len(), self.called().into_iter())
    }

    /// The signatures of all methods called through a table.
    fn called(&self) -> Vec<StrId> {
        let through_interfaces = self.icalls.keys().chain(self.slot_calls.keys());
        self.vcalls.iter().chain(through_interfaces).chain(&self.dyncalls).copied().collect()
    }

    /// The positions in `allocated` of the classes that are or extend `cls`, which
    /// `dispatch_targets` has paired.
    pub fn instances(&self, cls: ClassId) -> &[u32] {
        self.dispatched.descendants(cls)
    }

    /// Finds the method, or for a proxy signature the proxy, of `cls` a call of `sig` reaches.
    pub fn target(&mut self, cls: ClassId, sig: StrId) -> R<Option<GlobalId>> {
        match proxies::is_proxy(self.world.pool.str(sig)) {
            true => proxies::proxy(self.world, &self.classes.lookup_order(cls), sig),
            false => self.classes.resolve(self.world, cls, sig),
        }
    }

    /// The implementations and proxies of called methods in allocated classes not reached
    /// before (Scala Native's `Reach.reachDynamicMethodTargets` for proxies): of the methods
    /// called since the last time in all classes, and of all in the classes allocated since then.
    pub fn dispatch_targets(&mut self) -> R<Vec<GlobalId>> {
        let called = self.called().into_iter();
        let pairs = self.dispatched.pairs(self.world, &self.classes, &self.allocated, called)?;
        self.resolved += pairs.len();
        let mut out = Vec::new();
        for pair in pairs {
            let Some(target) = self.target(pair.cls, pair.sig)? else { continue };
            self.dispatched.record(&pair, target);
            out.push(target);
        }
        Ok(out)
    }

    /// Finds the target of a call of `sig` on allocated class `cls` as `target` does, by what
    /// `dispatch_targets` found where it paired them.
    pub fn dispatched_target(&mut self, cls: ClassId, sig: StrId) -> R<Option<GlobalId>> {
        match self.dispatched.known(cls, sig) {
            Some(target) => Ok(target),
            None => self.target(cls, sig),
        }
    }
}
