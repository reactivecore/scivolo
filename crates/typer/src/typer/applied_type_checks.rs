// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! The checks of the applied type trees of a typed unit outside patterns (dotty's
//! `checkAppliedType` as `PostTyper` runs it).

use super::{Typer, errors};
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use rustc_hash::FxHashSet;
use std::cell::Cell;
use std::ops::ControlFlow;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// The full name of the module of the compile-time operations on `Int`.
const COMPILETIME_INT: &str = "scala.compiletime.ops.int$";

impl Typer<'_> {
    /// Reports each applied type tree outside patterns in unit `root` with an argument outside the
    /// bounds of its parameter, as `V[Int]` for `type V[A <: AnyRef]` (E057), and each applying
    /// an abstract higher-kinded type to a wildcard, as `G[?]` for a type parameter `G[_]` (E043)
    /// (dotty's `checkAppliedType`). Applications with a wildcard argument are not bounds-checked,
    /// nor arguments or bounds with abstract types inside a `case`, where GADT bounds may hold.
    pub fn check_applied_types(&mut self, root: TNodeId) {
        let mut applied = Vec::new();
        let mut patterns = FxHashSet::default();
        let cases = Cell::new(0u32);
        let owner = self.u.root();
        let mut enter = |tpd: &mut Tpd, t: TNodeId, _| {
            if patterns.contains(&t) {
                return Walk::Skip;
            }
            match *tpd.tree(t) {
                T::CaseDef { pat, .. } => {
                    patterns.insert(pat);
                    cases.set(cases.get() + 1);
                }
                T::AppliedTypeTree { .. } => applied.push((t, cases.get() > 0)),
                _ => {}
            }
            Walk::Children
        };
        let mut leave = |tpd: &mut Tpd, t: TNodeId, _| {
            if matches!(tpd.tree(t), T::CaseDef { .. }) {
                cases.set(cases.get() - 1);
            }
            ControlFlow::Continue(())
        };
        tpd::traverse_up(&mut self.tpd, root, owner, &mut enter, &mut leave);
        for (t, in_case) in applied {
            self.check_applied_type(t, in_case);
        }
    }

    /// Checks applied type tree `t`, inside a `case` if `in_case`.
    fn check_applied_type(&mut self, t: TNodeId, in_case: bool) {
        let T::AppliedTypeTree { tpt, args } = *self.tpd.tree(t) else { return };
        let tycon = self.tpd.tpe(tpt);
        let args = self.tpd.items(args).to_vec();
        let arg_types: Vec<TypeId> = args.iter().map(|&a| self.tpd.tpe(a)).collect();
        let tpe = self.tpd.tpe(t);
        if matches!(self.u.ty(tpe), Type::Error | Type::And(..) | Type::Or(..))
            || arg_types.iter().any(|&a| matches!(self.u.ty(a), Type::Error | Type::ByName(_)))
        {
            return;
        }
        if self.is_unreducible_wild(tycon, &arg_types) {
            let msg = errors::unreducible_application(&self.u.show_user(tycon));
            self.error_at(self.tpd.span(t), msg);
            return;
        }
        let Some(bounds) = self.param_bounds(tycon, &arg_types) else { return };
        for ((&a, &arg), bounds) in args.iter().zip(&arg_types).zip(bounds) {
            let Some((lo, hi)) = self.u.bounds(bounds) else { continue };
            if in_case && (self.has_abstract_part(arg) || self.has_abstract_part(bounds)) {
                continue;
            }
            let outer = self.u.set_checks_bounds_or_self_type(true);
            let upper = self.is_nothing_arg(arg) || self.types().frozen_conforms(arg, hi);
            let lower = self.types().frozen_conforms(lo, arg);
            self.u.set_checks_bounds_or_self_type(outer);
            let at = self.tpd.span(a).focus();
            let shown = self.u.show_user(arg);
            if !upper {
                let msg = errors::does_not_conform_to_bound(&shown, "upper", &self.u.show_user(hi));
                self.error_at(at, msg);
            }
            if !lower {
                let msg = errors::does_not_conform_to_bound(&shown, "lower", &self.u.show_user(lo));
                self.error_at(at, msg);
            }
        }
    }

    /// Whether `tycon` applied to `args` is an abstract higher-kinded type applied to a wildcard
    /// (dotty's `isUnreducibleWild`); opaque types and `scala.compiletime.ops.int.S` of one
    /// argument are left out.
    pub fn is_unreducible_wild(&mut self, tycon: TypeId, args: &[TypeId]) -> bool {
        let Some((_, s)) = self.tycon_symbol(tycon) else { return false };
        if !matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam)
            || self.u.symbol(s).flags.has(tasty::tags::OPAQUE)
            || args.len() == 1 && self.is_compiletime_succ(s)
            || !args.iter().any(|&a| self.u.bounds(a).is_some())
        {
            return false;
        }
        self.complete(s);
        let info = self.u.info(s);
        match self.u.lambda(info).map(|l| l.result) {
            Some(result) => self.u.bounds(result).is_some(),
            None => self.u.bounds(info).is_some_and(|(_, hi)| self.u.lambda(hi).is_some()),
        }
    }

    /// The bounds of the type parameters of `tycon`, instantiated with `args`, as seen from the
    /// prefix of `tycon` (dotty's `paramInfoAsSeenFrom`), the upper bound `Object` of a Java
    /// class's parameter as `Any` (dotty's `FromJavaObject`); none if an argument is a wildcard or
    /// `tycon` is not a class, alias or abstract type taking parameters.
    fn param_bounds(&mut self, tycon: TypeId, args: &[TypeId]) -> Option<Vec<TypeId>> {
        if args.iter().any(|&a| self.u.bounds(a).is_some()) {
            return None;
        }
        let Some((prefix, s)) = self.tycon_symbol(tycon) else {
            return instantiated_params(self.u, tycon, args);
        };
        self.complete(s);
        let seen = |t: &mut Self, info: TypeId| match (prefix, t.u.symbol(s).owner) {
            (Some(p), Some(o)) if t.u.is_class(o) => t.u.as_seen_from(info, p, o),
            _ => info,
        };
        if self.u.symbol(s).kind == Kind::Class {
            let params = self.u.type_params(s);
            if params.len() != args.len() {
                return None;
            }
            let infos = params.into_iter().map(|p| {
                self.complete(p);
                let info = self.u.info(p);
                let info = seen(self, info);
                let info = self.u.subst_approx(info, s, args);
                match self.u.bounds(info) {
                    Some((lo, hi))
                        if self.is_java_member(p)
                            && self.u.class_symbol(hi) == Some(self.u.defn().object) =>
                    {
                        self.u.intern_type(Type::Bounds(lo, tasty::ANY))
                    }
                    _ => info,
                }
            });
            return Some(infos.collect());
        }
        let info = self.u.info(s);
        let info = seen(self, info);
        let lambda = match self.u.lambda(info) {
            Some(_) => info,
            None => self.u.type_alias(info).or_else(|| self.u.bounds(info).map(|(_, hi)| hi))?,
        };
        instantiated_params(self.u, lambda, args)
    }

    /// Whether `s` is `scala.compiletime.ops.int.S`.
    fn is_compiletime_succ(&mut self, s: SymbolId) -> bool {
        let Some(owner) = self.u.symbol(s).owner else { return false };
        self.u.symbol(s).name == "S" && self.u.full_name(owner) == COMPILETIME_INT
    }

    /// Whether `t` refers to a type parameter or an abstract type member.
    fn has_abstract_part(&mut self, t: TypeId) -> bool {
        let mut found = false;
        self.u.map_type(t, &mut |u, part| {
            if let Some(s) = u.sym_of(part) {
                found |= match u.symbol(s).kind {
                    Kind::TypeParam => true,
                    Kind::Type => u.alias_of(s).is_none(),
                    _ => false,
                };
            }
            None
        });
        found
    }

    /// The prefix and symbol of type constructor `tycon`, a reference to a type symbol.
    fn tycon_symbol(&mut self, tycon: TypeId) -> Option<(Option<TypeId>, SymbolId)> {
        match *self.u.ty(tycon) {
            Type::Sym(p, s) if self.u.is_type_symbol(s) => Some((p, s)),
            Type::TypeRef(p, _) => self.u.resolve_ref(tycon).map(|s| (Some(p), s)),
            _ => None,
        }
    }
}

/// The bounds of the parameters of type lambda `lambda`, instantiated with `args`.
fn instantiated_params(u: &mut Universe, lambda: TypeId, args: &[TypeId]) -> Option<Vec<TypeId>> {
    let (binder, names, params) = u.lambda(lambda).map(|l| (l.binder, l.names(), l.params.to_vec()))?;
    if params.len() != args.len() {
        return None;
    }
    Some(params.into_iter().map(|(_, b)| u.subst(b, binder, &names, args)).collect())
}
