// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! The types of a transparent inline call made fully defined before it expands.

use super::{Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Instantiates the type arguments of `call` (dotty's `isFullyDefined` with
    /// `ForceDegree.flipBottom` on `callTypeArgs`), the type variables of its implicit arguments and
    /// those of its other arguments, unless its type selects a member of one
    /// (`open_members`), then substitutes the instances in its types.
    pub fn define_call_types(&mut self, call: TNodeId) -> Result<(), Refusal> {
        let (mut t, mut implicit_args) = (call, Vec::new());
        loop {
            match *self.tpd.tree(t) {
                T::Apply { fun, args } => {
                    let tpe = self.tpd.tpe(fun);
                    let info = self.method_info(tpe).unwrap_or(tpe);
                    if self.u.method(info).is_some_and(|m| m.implicit) {
                        implicit_args.extend_from_slice(self.tpd.items(args));
                    }
                    t = fun;
                }
                T::TypeApply { fun, args } => {
                    for a in self.tpd.items(args).to_vec() {
                        let tpe = self.fully_defined(self.tpd.tpe(a))?;
                        self.tpd.get_mut(a).tpe = Some(tpe);
                    }
                    t = fun;
                }
                _ => break,
            }
        }
        for a in implicit_args {
            if self.has_union_bounded_var(a) {
                return Err(Refusal::gap(
                    "type variable bounded by an alias of a union in an implicit argument",
                ));
            }
            self.define_tree(a)?;
        }
        if !self.open_members(call).is_empty() {
            return Ok(());
        }
        self.define_tree(call)
    }

    /// Finds the type members of arguments in the type of `call` whose variables stay open in its
    /// expansion, as `s.St` of `ig(of(1))` for `ig(s: S): s.St`: those of an argument whose type
    /// has a type variable without instance, unless the argument has a type argument inferred
    /// before, as `of(Some(1))` has that of `Some`, for which dotty's expansion no longer knows the
    /// argument (its `SkolemizedArgs`).
    pub fn open_members(&mut self, call: TNodeId) -> Vec<TypeId> {
        let tpe = self.zonk(self.tpd.tpe(call));
        if !self.u.has_var(tpe) {
            return Vec::new();
        }
        let (mut members, mut unknown) = (Vec::new(), Vec::new());
        self.u.for_each_part(tpe, &mut |u, part| {
            if let Type::TypeRef(prefix, _) | Type::Sym(Some(prefix), _) = *u.ty(part)
                && let Type::Skolem(_, value) = *u.ty(prefix)
            {
                members.push((part, value));
            }
        });

        let mut t = call;
        while let T::Apply { fun, args } | T::TypeApply { fun, args } = *self.tpd.tree(t) {
            for a in self.tpd.items(args).to_vec() {
                if matches!(self.tpd.tree(t), T::Apply { .. }) && self.has_settled_type_arg(a) {
                    let tpe = self.zonk(self.tpd.tpe(a));
                    unknown.push(self.u.widen(tpe));
                }
            }
            t = fun;
        }
        members.retain(|(_, value)| !unknown.contains(value));
        members.into_iter().map(|(member, _)| member).collect()
    }

    /// Checks whether `t` contains an inferred type argument that is no type variable without
    /// instance.
    fn has_settled_type_arg(&mut self, t: TNodeId) -> bool {
        if let T::TypeApply { args, .. } = *self.tpd.tree(t) {
            for a in self.tpd.items(args).to_vec() {
                let tpe = self.zonk(self.tpd.tpe(a));
                if matches!(self.tpd.tree(a), T::TypeTree { inferred: true }) && self.u.var(tpe).is_none() {
                    return true;
                }
            }
        }
        self.tpd.children(t).into_iter().any(|c| self.has_settled_type_arg(c))
    }

    /// Whether a type in `t` has a type variable without instance whose bound widens to an alias
    /// of a union.
    fn has_union_bounded_var(&mut self, t: TNodeId) -> bool {
        let mut vars = Vec::new();
        if let Some(tpe) = self.tpd.get(t).tpe {
            let tpe = self.zonk(tpe);
            self.u.for_each_part(tpe, &mut |u, part| vars.extend(u.var(part)));
        }
        for v in vars {
            let (lo, hi) = self.constraint.bounds(v);
            for b in [lo, hi] {
                let b = self.zonk(b);
                let w = self.u.widen(b);
                let d = self.u.dealias(w);
                if d != w && matches!(self.u.ty(d), Type::Or(..)) {
                    return true;
                }
            }
        }
        self.tpd.children(t).into_iter().any(|c| self.has_union_bounded_var(c))
    }

    /// Instantiates the type variables in the types in `t` and substitutes the instances.
    pub fn define_tree(&mut self, t: TNodeId) -> Result<(), Refusal> {
        self.define_tree_by(t, &mut |typer, tpe| typer.fully_defined(tpe))
    }

    /// Instantiates the type variables made from the `fresh`th on in the types in `t` and
    /// substitutes the instances, leaving the older ones open.
    pub fn define_tree_since(&mut self, t: TNodeId, fresh: usize) -> Result<(), Refusal> {
        self.define_tree_by(t, &mut |typer, tpe| typer.fully_defined_since(tpe, fresh))
    }

    fn define_tree_by(
        &mut self,
        t: TNodeId,
        define: &mut dyn FnMut(&mut Self, TypeId) -> Result<TypeId, Refusal>,
    ) -> Result<(), Refusal> {
        let closure = self.tpd.sym(t).filter(|s| self.syms.closure_syms.contains(s));
        if let Some(tpe) = self.tpd.get(t).tpe {
            let tpe = define(self, tpe)?;
            self.tpd.get_mut(t).tpe = Some(tpe);
        }
        if let Some(s) = closure {
            let info = self.u.info(s);
            let info = define(self, info)?;
            self.u.set_info(s, info);
        }
        for c in self.tpd.children(t) {
            self.define_tree_by(c, define)?;
        }
        Ok(())
    }
}
