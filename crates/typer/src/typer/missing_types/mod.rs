// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! References to type members their prefix does not have, in the signatures of the methods a
//! unit refers to (dotty's `MissingType` from `TypeErasure.sigName` as the pickler meets it).

mod message;

use super::Typer;
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use std::ops::ControlFlow;
use tasty::{Kind, NameId, Type, TypeId};

/// How many types the look at a signature or for a member passes through.
const MAX_STEPS: u32 = 32;

/// A type member `name` its prefix `prefix` does not have.
pub struct Missing {
    prefix: TypeId,
    name: NameId,
}

impl Typer<'_> {
    /// Reports each reference to a method in unit `root` whose signature, as seen from the
    /// reference's prefix, names a type member its prefix does not have: `t.lift` for
    /// `trait T { self: { type M = Int } => def lift(x: Int): self.M }` and `t: T`, a member of a
    /// self type of a self type, a member of a skolem of `Nothing` (dotty's `MissingType` thrown by
    /// `TypeErasure.sigName` while pickling). Only these references are looked at: the types of
    /// the other trees are not erased here.
    pub fn check_missing_types(&mut self, root: TNodeId) {
        let mut found = Vec::new();
        let mut enter = |tpd: &mut Tpd, t: TNodeId, _| {
            if matches!(tpd.tree(t), T::Ident { .. } | T::Select { .. }) && !tpd.is_type_tree(t) {
                found.push(t);
            }
            Walk::Children
        };
        let mut leave = |_: &mut Tpd, _: TNodeId, _| ControlFlow::Continue(());
        let owner = self.u.root();
        tpd::traverse_up(&mut self.tpd, root, owner, &mut enter, &mut leave);

        for t in found {
            let node = self.tpd.get(t);
            let (Some(tpe), Some(sym)) = (node.tpe, node.sym) else { continue };
            if self.u.symbol(sym).kind != Kind::Def {
                continue;
            }
            let signature = self.u.widen(tpe);
            if let Some(missing) = self.missing_in_signature(signature, MAX_STEPS) {
                let msg = self.missing_type_message(missing);
                self.error_at(self.tpd.span(t), msg);
            }
        }
    }

    /// The first type member a part of `t` that its erasure looks at refers to and its prefix
    /// lacks: of a method its parameter and result types, of an abstract type or alias its upper
    /// bound or right-hand side, of an array its element type, of an intersection or union both
    /// sides (dotty's `sigName`).
    fn missing_in_signature(&mut self, t: TypeId, steps: u32) -> Option<Missing> {
        let steps = steps.checked_sub(1)?;
        match *self.u.ty(t) {
            Type::Method { params, result, .. } => {
                let params: Vec<TypeId> = self.u.params_of(params).iter().map(|&(_, p)| p).collect();
                params.into_iter().chain([result]).find_map(|p| self.missing_in_signature(p, steps))
            }
            Type::Poly { result, .. } => self.missing_in_signature(result, steps),
            Type::And(a, b) | Type::Or(a, b, _) => {
                self.missing_in_signature(a, steps).or_else(|| self.missing_in_signature(b, steps))
            }
            Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Flexible(p) | Type::Rec(_, p) => {
                self.missing_in_signature(p, steps)
            }
            Type::Applied(tycon, args) => {
                if self.u.is_array(t) {
                    let elem = self.u.types_of(args)[0];
                    return self.missing_in_signature(elem, steps);
                }
                match self.u.class_symbol(tycon) {
                    Some(_) => None,
                    None => self.missing_in_signature(tycon, steps),
                }
            }
            Type::Sym(prefix, s) if self.u.symbol(s).kind == Kind::Type => {
                let name = self.u.intern_name(&self.u.symbol(s).name.clone());
                if let Some(prefix) = prefix
                    && !self.has_type_member(prefix, name, steps)
                {
                    return Some(Missing { prefix, name });
                }
                self.missing_in_super_type(t, steps)
            }
            Type::TypeRef(prefix, name) => {
                if !self.has_type_member(prefix, name, steps) {
                    return Some(Missing { prefix, name });
                }
                self.missing_in_super_type(t, steps)
            }
            Type::TermRef(..) | Type::This(_) | Type::Skolem(..) | Type::Sym(..) => {
                let underlying = self.u.widen_once(t)?;
                self.missing_in_signature(underlying, steps)
            }
            Type::Match { bound, .. } => self.missing_in_signature(bound, steps),
            _ => None,
        }
    }

    /// The first missing type member in the right-hand side or upper bound of type reference `t`.
    fn missing_in_super_type(&mut self, t: TypeId, steps: u32) -> Option<Missing> {
        let dealiased = self.u.dealias_step(t);
        if dealiased != t {
            return self.missing_in_signature(dealiased, steps);
        }
        let s = self.u.resolve_ref(t)?;
        let info = match self.u.sym_ref(t) {
            Some((Some(prefix), _)) => self.u.member_info(prefix, s),
            _ => self.u.info(s),
        };
        let (_, hi) = self.u.bounds(info)?;
        self.missing_in_signature(hi, steps)
    }

    /// Whether prefix `t` has a type member named `name`, or this check cannot tell: of `C.this`
    /// those of `C` and its given self type, of a path those of its type, of a refined type its
    /// refinements' and its parent's, of an intersection those of either side, of a class type
    /// those of the class; `Nothing` has none.
    fn has_type_member(&mut self, t: TypeId, name: NameId, steps: u32) -> bool {
        let Some(steps) = steps.checked_sub(1) else { return true };
        match *self.u.ty(t) {
            Type::This(c) => {
                let Some(c) = self.u.class_symbol(c) else { return true };
                if !self.u.member(c, name).is_empty() {
                    return true;
                }
                self.u.given_self_type(c).is_some_and(|s| self.has_type_member(s, name, steps))
            }
            Type::Refined(p, n, _) => n == name || self.has_type_member(p, name, steps),
            Type::And(a, b) => self.has_type_member(a, name, steps) || self.has_type_member(b, name, steps),
            Type::Annotated(p, _) | Type::Flexible(p) | Type::Rec(_, p) => {
                self.has_type_member(p, name, steps)
            }
            Type::TermRef(..) | Type::Skolem(..) | Type::Sym(..) if self.is_path_type(t) => {
                self.u.widen_once(t).is_none_or(|w| self.has_type_member(w, name, steps))
            }
            _ => {
                let dealiased = self.u.dealias(t);
                if dealiased != t {
                    return self.has_type_member(dealiased, name, steps);
                }
                let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
                match self.u.sym_of(tycon).or_else(|| self.u.resolve_ref(tycon)) {
                    Some(class) if self.u.is_class(class) => !self.u.member(class, name).is_empty(),
                    _ => true,
                }
            }
        }
    }

    /// Whether `t` is a term reference or skolem, whose members are those of its type.
    fn is_path_type(&self, t: TypeId) -> bool {
        match *self.u.ty(t) {
            Type::Sym(_, s) => self.u.symbol(s).kind.is_term(),
            Type::TermRef(..) | Type::Skolem(..) => true,
            _ => false,
        }
    }
}
