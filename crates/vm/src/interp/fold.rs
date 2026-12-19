//! Folds a method's link-time conditions into jumps and drops the blocks no longer reached.

use crate::Vm;
use crate::linktime::simple_gap;
use nir::{Body, Cond, Defn, DefnKind, Inst};
use std::rc::Rc;

impl Vm {
    /// `defn` with its link-time conditions folded, `defn` itself if it has none, or `None` if
    /// one reads a property only an accessor method provides.
    pub fn fold_linktime(&mut self, defn: Rc<Defn>) -> Option<Rc<Defn>> {
        let DefnKind::Define { ty, body } = &defn.kind else { return Some(defn) };
        if !body.insts.iter().any(|i| matches!(i, Inst::LinktimeIf(..))) {
            return Some(defn);
        }
        let mut insts = Vec::with_capacity(body.insts.len());
        for inst in &body.insts {
            insts.push(match inst {
                Inst::LinktimeIf(cond, then, other) => {
                    if !self.plain(cond) {
                        return None;
                    }
                    let taken = self.linktime_cond(cond, defn.name).ok()?;
                    Inst::Jump(if taken { then } else { other }.clone())
                }
                inst => inst.clone(),
            });
        }
        let body = Body { insts, ..body.clone() }.reachable();
        Some(Rc::new(Defn { kind: DefnKind::Define { ty: *ty, body }, ..(*defn).clone() }))
    }

    /// Whether `cond` reads only properties the VM knows, with no accessor to call.
    fn plain(&mut self, cond: &Cond) -> bool {
        match cond {
            Cond::Complex { left, right, .. } => self.plain(left) && self.plain(right),
            Cond::Simple { property, comp, value, .. } => {
                let name = self.world.pool.str(*property).to_owned();
                simple_gap(self.world.pool.val(*value), *comp).is_none() && self.property_value(&name).is_ok()
            }
        }
    }
}
