// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! Types of transparent inline calls that select a type member of an argument whose type
//! variables are open (dotty's `SkolemizedArgs`).

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Kind, Symbol, SymbolId, TypeId, TypeVars};

impl Typer<'_> {
    /// Gives expansion `inlined` of call `call` the type of the call where that selects a type
    /// member of an argument with the same meaning, as `s.St` for `ig(s: S): s.St`: the variables
    /// in it stay those of the argument until the member is resolved. In another type of an
    /// expansion written with such a member, as `Some[s.St]` of `Some(s.v)`, the member replaces its
    /// variable; an expansion typed by class parameters keeps its type.
    pub fn keep_member_type(&mut self, call: TNodeId, inlined: TNodeId) {
        let members = self.open_members(call);
        if members.is_empty() {
            if let Some(reference) = self.argument_member(call, inlined) {
                self.tpd.get_mut(inlined).tpe = Some(reference);
            }
            return;
        }
        let written = self.written_with_member(inlined);
        if written == Some(false) {
            return;
        }

        let expanded = self.zonk(self.tpd.tpe(inlined));
        let called = self.zonk(self.tpd.tpe(call));
        let whole = self.selected_on_skolems(called).iter().all(|(m, _)| members.contains(m));
        for selected in whole.then_some(called).into_iter().chain(members.iter().copied()) {
            if self.conforms(expanded, selected) && self.conforms(selected, expanded) {
                self.tpd.get_mut(inlined).tpe = Some(selected);
                return;
            }
        }
        if written == Some(true) {
            let aliased: Vec<(TypeId, TypeId)> =
                members.into_iter().map(|m| (self.member_alias(m), m)).collect();
            let tpe = self.u.map_type(expanded, &mut |_, part| {
                aliased.iter().find(|&&(alias, _)| alias == part).map(|&(_, member)| member)
            });
            self.tpd.get_mut(inlined).tpe = Some(tpe);
        }
    }

    /// Determines the type variable or other type that type member `member` stands for.
    fn member_alias(&mut self, member: TypeId) -> TypeId {
        let alias = self.u.dealias(member);
        self.zonk(alias)
    }

    /// Determines whether the type of expansion `t` as dotty infers it is written with a type member,
    /// as that of `s.get` declared `def get: St`, or only with class parameters, as for
    /// `class Sb[A](a: A) extends S { type St = A; def get: A = a }`; `None` where neither occurs. A
    /// `val` of a class keeps its own type and counts as written with a member; the type member that is
    /// the type of a local value is resolved where the value goes out of scope.
    fn written_with_member(&mut self, t: TNodeId) -> Option<bool> {
        match *self.tpd.tree(t) {
            T::Inlined { expansion: e, .. } | T::Block { expr: e, .. } => return self.written_with_member(e),
            T::Typed { tpt, .. } => {
                let written = self.tpd.tpe(tpt);
                return Some(self.mentions_type_member(written));
            }
            _ => {}
        }
        let member = self.tpd.sym(self.tpd.meth_part(t))?;
        if self.u.symbol(member).kind == Kind::Val {
            return Some(self.is_class_member(member) || self.has_inner_member(t));
        }
        self.declared_with_member(t)
    }

    /// Determines whether the declared type of the member `t` selects or calls has a type member,
    /// also one that the receiver's type gives for a class parameter, as `s.opt.get` for
    /// `def opt: Option[St]`, or a type argument for one of a method, as `Some(s.get)`; `None` if it
    /// has neither a type member nor a type parameter.
    fn declared_with_member(&mut self, t: TNodeId) -> Option<bool> {
        let part = self.tpd.meth_part(t);
        let member = self.tpd.sym(part)?;
        let info = self.u.info(member);
        let declared = self.types().final_result(info);
        if self.mentions_type_member(declared) {
            return Some(true);
        }

        let mut call = t;
        while let T::Apply { fun, .. } = *self.tpd.tree(call) {
            call = fun;
        }
        if let T::TypeApply { args, .. } = *self.tpd.tree(call) {
            let args = self.tpd.items(args).to_vec();
            let types: Vec<TypeId> = args.into_iter().map(|a| self.tpd.tpe(a)).collect();
            return Some(types.into_iter().any(|t| self.mentions_type_member(t)));
        }
        let class = self.u.symbol(member).owner.filter(|&o| self.u.is_class(o))?;
        let of_class = self.refers_to_type(declared, |s| s.kind == Kind::TypeParam && s.owner == Some(class));
        if !of_class {
            return None;
        }
        let T::Select { qualifier, .. } = *self.tpd.tree(part) else { return Some(false) };
        let receiver = self.zonk(self.tpd.tpe(qualifier));
        let receiver = self.u.widen(receiver);
        Some(self.mentions_type_member(receiver) || self.declared_with_member(qualifier) == Some(true))
    }

    /// Checks whether `t` has a type that is a member of a class or an alias, not a parameter.
    fn mentions_type_member(&mut self, t: TypeId) -> bool {
        self.refers_to_type(t, |s| s.kind == Kind::Type)
    }

    /// Checks whether `t` refers to a type for which `is` holds, by symbol or by name.
    fn refers_to_type(&mut self, t: TypeId, is: impl Fn(&Symbol) -> bool) -> bool {
        let mut parts = Vec::new();
        self.u.for_each_part(t, &mut |_, part| parts.push(part));
        parts.into_iter().any(|part| self.u.referenced(part).is_some_and(|s| is(self.u.symbol(s))))
    }

    /// Finds the type members of arguments in the type of `call` whose variables stay open in its
    /// expansion, as `s.St` of `ig(of(1))` for `ig(s: S): s.St`: those of an argument whose type
    /// has a type variable without instance, unless dotty copies the argument
    /// (`is_copied`), as `of(Some(1))`, without typing the call again (`has_instantiated_var`): its
    /// expansion then no longer knows the argument (its `SkolemizedArgs`).
    pub fn open_members(&mut self, call: TNodeId) -> Vec<TypeId> {
        let tpe = self.zonk(self.tpd.tpe(call));
        if !self.u.has_var(tpe) {
            return Vec::new();
        }
        let (mut members, mut unknown) = (self.selected_on_skolems(tpe), Vec::new());

        let mut t = call;
        while let T::Apply { fun, args } | T::TypeApply { fun, args } = *self.tpd.tree(t) {
            let args = self.tpd.items(args).to_vec();
            let is_apply = matches!(self.tpd.tree(t), T::Apply { .. });
            if is_apply && !args.iter().chain([&fun]).any(|&a| self.has_instantiated_var(a)) {
                for a in args.into_iter().filter(|&a| self.is_copied(a)).collect::<Vec<_>>() {
                    let tpe = self.zonk(self.tpd.tpe(a));
                    unknown.push(self.u.widen(tpe));
                }
            }
            t = fun;
        }
        members.retain(|(_, value)| !unknown.contains(value));
        members.into_iter().map(|(member, _)| member).collect()
    }

    /// Checks whether `s` is a member of a class.
    fn is_class_member(&self, s: SymbolId) -> bool {
        self.u.symbol(s).owner.is_some_and(|o| self.u.is_class(o))
    }

    /// Checks whether a type member is a part of the type of value reference `t`, not that type.
    fn has_inner_member(&mut self, t: TNodeId) -> bool {
        let tpe = self.tpd.tpe(t);
        let tpe = self.u.widen(tpe);
        let tpe = self.zonk(tpe);
        self.u.dealias(tpe) == tpe && self.mentions_type_member(tpe)
    }

    /// Checks whether the type of `t` has a type variable with an instance: dotty then types the
    /// call `t` is a part of again before it expands it (its `TypedTreeCopier`), so that the
    /// expansion knows all arguments.
    fn has_instantiated_var(&self, t: TNodeId) -> bool {
        self.u.any_part(self.tpd.tpe(t), &mut |u, part| {
            u.var(part).is_some_and(|v| self.constraint.instance(v).is_some())
        })
    }

    /// Checks whether dotty copies `t` before it expands a call `t` is an argument of: `t` contains
    /// an inferred type argument that is no type variable without instance, a method with a parameter
    /// clause, as function values and classes have, or an import (its `stripper` in `inlineCall`).
    fn is_copied(&mut self, t: TNodeId) -> bool {
        let copied = match *self.tpd.tree(t) {
            T::TypeApply { args, .. } => self.tpd.items(args).to_vec().into_iter().any(|a| {
                let tpe = self.zonk(self.tpd.tpe(a));
                matches!(self.tpd.tree(a), T::TypeTree { inferred: true }) && self.u.var(tpe).is_none()
            }),
            T::DefDef { paramss, .. } => !paramss.is_empty(),
            T::Import { .. } => true,
            _ => false,
        };
        copied || self.tpd.children(t).into_iter().any(|c| self.is_copied(c))
    }
}
