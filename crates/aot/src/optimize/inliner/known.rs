//! What is known about values of the body being built: a box made here holds its primitive, and which
//! objects and addresses are not null.

use super::Inliner;
use super::frame::{Frame, fits};
use crate::codegen::{self, CLASS};
use crate::optimize::closed_world::class_of;
use nir::{Comp, Conv, GlobalId, Inst, Local, Op, Type, TypeId, Val, ValId};
use rustc_hash::FxHashSet;

impl Inliner<'_, '_> {
    /// Lets local `id` stand for the result of `op` if that loads the primitive of a box made here,
    /// compares a value that is or is never null with null, is a type test all objects `obj` can be
    /// pass or none, or is a null pointer; returns whether it does.
    pub fn evaluate(&mut self, id: Local, op: &Op, frame: &mut Frame) -> bool {
        let result = match *op {
            Op::Comp { comp: comp @ (Comp::Ieq | Comp::Ine), l, r, .. } => {
                let equal = self.null_test(l, r);
                equal.map(|equal| if equal == matches!(comp, Comp::Ieq) { Val::True } else { Val::False })
            }
            Op::Is { ty, obj } => self.type_test(obj, ty).map(|is| if is { Val::True } else { Val::False }),
            Op::Conv { conv: Conv::Bitcast, ty, value } => {
                let pool = &self.services.world.pool;
                (matches!(pool.val(value), Val::Null) && matches!(pool.ty(ty), Type::Ptr))
                    .then_some(Val::Null)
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

    /// Whether `obj` is not null and an instance of type `ty`, if that is known.
    fn type_test(&mut self, obj: ValId, ty: TypeId) -> Option<bool> {
        let pool = &self.services.world.pool;
        if matches!(pool.val(obj), Val::Null) {
            return Some(false);
        }
        let Type::Ref { name: wanted, .. } = *pool.ty(ty) else { return None };
        let (class, exact) = self.class_known(obj)?;
        let is = self.optimizer.closed.is_instance(class, exact, wanted)?;
        (!is || self.is_object(obj)).then_some(is)
    }

    /// Determines whether `obj` is null or an instance of type `ty` by its static type, as a box made
    /// here or as a class constant.
    pub fn fits_class(&mut self, obj: ValId, ty: TypeId) -> bool {
        let Type::Ref { name: wanted, .. } = *self.services.world.pool.ty(ty) else { return false };
        let Some((class, _)) = self.class_known(obj) else { return false };
        self.optimizer.closed.is_instance(class, true, wanted) == Some(true)
    }

    /// The class or trait of which `v` is an instance if not null, and whether of exactly that class.
    fn class_known(&mut self, v: ValId) -> Option<(GlobalId, bool)> {
        if let Some(boxed) = self.boxed(v) {
            return Some((boxed.class, true));
        }
        match self.services.world.pool.val(v) {
            Val::ClassOf(_) => Some((self.services.world.top(CLASS), true)),
            _ => class_of(&self.services.world.pool, v),
        }
    }

    /// Whether the objects of `class` have field `name` and no other.
    fn is_only_field(&self, class: GlobalId, name: GlobalId) -> bool {
        let classes = &self.optimizer.closed.classes;
        let fields = classes.find(class).map(|class| &classes.get(class).field_list[..]);
        matches!(fields, Some(&[(field, ..)]) if field == name)
    }

    /// Whether `l` and `r`, one of which is null, are equal, if that is known.
    fn null_test(&self, l: ValId, r: ValId) -> Option<bool> {
        let null = |v: ValId| matches!(self.services.world.pool.val(v), Val::Null);
        match (null(l), null(r)) {
            (true, true) => Some(true),
            (false, true) => self.is_made(l).then_some(false),
            (true, false) => self.is_made(r).then_some(false),
            (false, false) => None,
        }
    }

    /// Whether `v` is an object, box or address made here or a class constant, so not null.
    fn is_made(&self, v: ValId) -> bool {
        let made = |l: &Local| self.allocated.contains(&l.0) || self.addresses.contains(&l.0);
        match self.services.world.pool.val(v) {
            Val::Local(l, _) => made(l) || self.boxed(v).is_some(),
            Val::ClassOf(_) => true,
            _ => false,
        }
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
        let Val::Local(_, ty) = *pool.val(v) else { return self.is_made(v) };
        let by_type =
            matches!(pool.ty(ty), Type::Ref { nullable: false, .. } | Type::Array { nullable: false, .. });
        by_type || self.is_made(v)
    }
}
