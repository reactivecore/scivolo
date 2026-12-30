//! The approximation of types of classes applied to arguments, shared by the variables in them.

use super::approx;
use crate::constraint::Constraint;
use crate::typer::zonk::{MAX_INSTANCE_ROUNDS, reduced_application, zonked};
use tasty::{ANY, NOTHING, Type, TypeId, TypeVars, Universe, VarId};

/// Approximates a type part by part.
pub struct Approximation<'a> {
    pub u: &'a mut Universe,
    pub constraint: &'a mut Constraint,
    /// Whether the parts so far are classes, their arguments and variables without bounds, so that
    /// what they become depends on the constraint alone.
    plain: bool,
    /// How many instances of variables are around the part.
    depth: usize,
}

impl<'a> Approximation<'a> {
    pub fn new(u: &'a mut Universe, constraint: &'a mut Constraint) -> Self {
        Approximation { u, constraint, plain: true, depth: 0 }
    }

    /// Approximates `t`: a class's arguments one by one and a variable by its instance, remembered
    /// if plain, other parts zonked and by `approx`.
    pub fn of(&mut self, t: TypeId) -> TypeId {
        if let Some((class, args)) = self.u.class_args(t) {
            let args = self.u.types_of(args).to_vec();
            let mapped: Vec<_> = args.iter().map(|&a| self.of(a)).collect();
            return if mapped == args { t } else { self.u.intern_applied(class, &mapped) };
        }
        if self.u.is_class_by_path(t) {
            return t;
        }
        if self.depth >= MAX_INSTANCE_ROUNDS {
            return self.of_other(t);
        }
        if let Some(v) = self.u.var(t) {
            return self.of_var(t, v);
        }
        match reduced_application(self.u, self.constraint, t) {
            Some(reduced) => self.of_nested(reduced),
            None => self.of_other(t),
        }
    }

    fn of_var(&mut self, t: TypeId, v: VarId) -> TypeId {
        if let Some(wild) = self.constraint.approximation(v) {
            return wild;
        }
        let around = std::mem::replace(&mut self.plain, true);
        let wild = match self.constraint.instance(v) {
            Some(inst) => self.of_nested(inst),
            None if self.constraint.bounds(v) == (NOTHING, ANY) => {
                let bounds = self.u.intern_type(Type::Bounds(NOTHING, ANY));
                self.u.intern_type(Type::Wildcard(Some(bounds)))
            }
            None => self.of_other(t),
        };
        if self.plain {
            self.constraint.remember_approximation(v, wild);
        }
        self.plain &= around;
        wild
    }

    fn of_nested(&mut self, t: TypeId) -> TypeId {
        self.depth += 1;
        let wild = self.of(t);
        self.depth -= 1;
        wild
    }

    fn of_other(&mut self, t: TypeId) -> TypeId {
        self.plain = false;
        let t = zonked(self.u, self.constraint, t, false);
        approx(self.u, self.constraint, t, &mut Vec::new())
    }
}
