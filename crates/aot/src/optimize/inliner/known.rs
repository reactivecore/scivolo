//! What is known about values of the body being built: a box made here holds its primitive, and some
//! receivers are not null.

use super::Inliner;
use super::frame::{Frame, fits};
use crate::codegen;
use nir::{Comp, GlobalId, Inst, Local, Op, Type, Val, ValId};
use rustc_hash::FxHashSet;

impl Inliner<'_, '_> {
    /// Lets local `id` stand for the result of `op` if that loads the primitive of a box made here
    /// or compares such a box, which is never null, with null; returns whether it does.
    pub fn read_box(&mut self, id: Local, op: &Op, frame: &mut Frame) -> bool {
        let result = match *op {
            Op::Comp { comp: comp @ (Comp::Ieq | Comp::Ine), l, r, .. } => {
                self.null_test(l, r).then_some(if matches!(comp, Comp::Ine) { Val::True } else { Val::False })
            }
            Op::Fieldload { ty, obj, name } => {
                let Some(boxed) = self.boxed(obj) else { return false };
                if !self.is_only_field(boxed.class, name) || !fits(&self.services.world.pool, boxed.value, ty)
                {
                    return false;
                }
                frame.bind(id, boxed.value);
                return true;
            }
            _ => None,
        };
        let Some(result) = result else { return false };
        frame.bind(id, ValId(self.services.world.pool.vals.intern(result)));
        true
    }

    /// Whether the objects of `class` have field `name` and no other.
    fn is_only_field(&self, class: GlobalId, name: GlobalId) -> bool {
        let classes = &self.optimizer.closed.classes;
        let fields = classes.find(class).map(|class| &classes.get(class).field_list[..]);
        matches!(fields, Some(&[(field, ..)]) if field == name)
    }

    /// Whether one of `l` and `r` is a box made here and the other is null.
    fn null_test(&self, l: ValId, r: ValId) -> bool {
        let null = |v: ValId| matches!(self.services.world.pool.val(v), Val::Null);
        (self.boxed(l).is_some() && null(r)) || (null(l) && self.boxed(r).is_some())
    }

    /// Finds the lookups of methods, by the index of their instruction, whose receiver is not null:
    /// it is an object made here, the `this` of method `g`, whose body is being built, of a type
    /// without null, or one that an earlier lookup or field access of the block has checked.
    pub fn safe_lookups(&self, g: GlobalId) -> Vec<bool> {
        let first = match self.insts.first() {
            Some(Inst::Label(_, params)) => params.first(),
            _ => None,
        };
        let this = first.filter(|p| codegen::is_this(self.services.world, g, p.ty));
        let is_unit = |ty| matches!(self.services.world.pool.ty(ty), Type::Unit);
        let mut checked = FxHashSet::default();
        let safe = self.insts.iter().map(|inst| {
            let (obj, lookup) = match inst {
                Inst::Label(..) => {
                    checked.clear();
                    return false;
                }
                Inst::Let { op: Op::Method { obj, .. }, .. } => (*obj, true),
                // A load of type `Unit` reads nothing and so checks nothing.
                Inst::Let { op: Op::Fieldload { ty, .. }, .. } if is_unit(*ty) => return false,
                Inst::Let { op: Op::Fieldload { obj, .. } | Op::Fieldstore { obj, .. }, .. } => (*obj, false),
                _ => return false,
            };
            let Val::Local(l, _) = *self.services.world.pool.val(obj) else { return false };
            let checked = !checked.insert(l.0);
            lookup && (checked || this.is_some_and(|p| p.id == l) || self.is_object(obj))
        });
        safe.collect()
    }

    /// Whether local `v` is an object by its type, or as it was made here.
    fn is_object(&self, v: ValId) -> bool {
        let pool = &self.services.world.pool;
        let Val::Local(l, ty) = *pool.val(v) else { return false };
        let by_type =
            matches!(pool.ty(ty), Type::Ref { nullable: false, .. } | Type::Array { nullable: false, .. });
        by_type || self.allocated.contains(&l.0) || self.boxed(v).is_some()
    }
}
