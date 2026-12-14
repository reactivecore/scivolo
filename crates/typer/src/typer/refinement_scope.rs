// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The scope of a refined type tree's members, the synthetic `<refinement>` class, and the
//! recursive type a refined type referring to it is closed over as (dotty's `RecType.closeOver`).

use super::{Refusal, Typer};
use crate::ctx::{Ctx, Level};
use crate::symbols::PendingType;
use crate::tpd::{TNodeId, Tpd, Tree as T, Walk, traverse_up};
use std::ops::ControlFlow;
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// `ctx` seeing the members of refinement class `class` of parent `parent`, its type members
    /// `items` entered ahead; the parent the refinements apply to, a recursive parent unpacked.
    pub fn refinement_scope(
        &mut self,
        class: SymbolId,
        parent: TypeId,
        items: &[NodeId],
        ctx: Ctx,
    ) -> (TypeId, Ctx) {
        let this = crate::defn::owner_prefix(self.u, class);
        let parent = match *self.u.ty(parent) {
            Type::Rec(binder, p) => self.u.rec_this_replaced(p, &[binder], this),
            _ => parent,
        };
        let cores = super::refinement_cores::refinement_cores(self.u, parent);
        if cores != [parent] {
            self.u.set_self_type(class, parent);
        }
        self.u.set_parents(class, cores);
        let level = self.levels.push(Some(ctx.level), Level::Members(class));
        let ctx = Ctx { level, ..ctx };
        for &r in items {
            let Tree::TypeDef { name, mods, .. } = *self.ast.tree(r) else { continue };
            let text = self.text(name.name).to_owned();
            let flags = self.ast.modifiers(mods).flags.to_type_flags();
            let sym = self.syms.define(self.u, self.names, &text, Kind::Type, class, flags);
            let bounds = self.u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
            self.u.set_info(sym, bounds);
            self.syms.by_tree.insert(r, sym);
            self.syms.pending_types.insert(sym, PendingType::Refinement(r, ctx));
        }
        (parent, ctx)
    }

    /// Whether `class` is the refinement class of a polymorphic function type.
    pub fn is_poly_function_refinement(&mut self, class: SymbolId) -> bool {
        self.u.symbol(class).name == names::nme::REFINE_CLASS
            && self.u.parents(class).into_iter().any(|p| self.u.is_class_named(p, crate::defn::POLY_FUNCTION))
    }

    /// Whether `info` of refinement member `sym` is an alias referring to `sym`.
    pub fn aliases_itself(&mut self, sym: SymbolId, info: TypeId) -> bool {
        let Some(a) = self.u.type_alias(info) else { return false };
        self.u.any_part(a, &mut |u, x| u.sym_of(x) == Some(sym))
    }

    /// `t` with `this` of refinement class `class` and its members replaced by the `this` of a
    /// recursive type around it and members selected on that, `t` itself if it has none.
    pub fn closed_refinement(&mut self, class: SymbolId, t: TypeId) -> TypeId {
        let this = crate::defn::owner_prefix(self.u, class);
        let binder = self.syms.fresh_binder();
        let rec_this = self.u.intern_type(Type::RecThis(binder));
        let mut found = false;
        let closed = self.u.map_type(t, &mut |u, part| {
            let replaced = match *u.ty(part) {
                _ if part == this => rec_this,
                Type::Sym(Some(p), s) if p == this => {
                    let name = u.interned_name(s);
                    let named = if u.is_type_symbol(s) {
                        Type::TypeRef(rec_this, name)
                    } else {
                        Type::TermRef(rec_this, name)
                    };
                    u.intern_type(named)
                }
                _ => return None,
            };
            found = true;
            Some(replaced)
        });
        if found { self.u.intern_type(Type::Rec(binder, closed)) } else { t }
    }

    /// Warns of each reference in typed refinement `tree` to a member of refinement class `class`
    /// not in `seen`, or to its `this` (dotty's `checkRefinementNonCyclic`); adds the members
    /// `tree` defines to `seen`.
    pub fn check_refinement_refs(&mut self, tree: TNodeId, class: SymbolId, seen: &mut Vec<SymbolId>) {
        let this = crate::defn::owner_prefix(self.u, class);
        let steps = std::cell::RefCell::new(Vec::new());
        let mut enter = |_: &mut Tpd, n: TNodeId, _| {
            steps.borrow_mut().push((true, n));
            Walk::Children
        };
        let mut leave = |_: &mut Tpd, n: TNodeId, _| {
            steps.borrow_mut().push((false, n));
            ControlFlow::Continue(())
        };
        traverse_up(&mut self.tpd, tree, class, &mut enter, &mut leave);
        for (entered, n) in steps.into_inner() {
            let sym = self.tpd.sym(n);
            let what = match self.tpd.tree(n) {
                T::TypeDef { .. } | T::ValDef { .. } | T::DefDef { .. } if !entered => {
                    seen.extend(sym);
                    continue;
                }
                _ if !entered => continue,
                T::This { .. } if self.tpd.tpe(n) == this => "self",
                T::Ident { .. } | T::Select { .. } => match sym {
                    Some(s) if self.u.symbol(s).owner == Some(class) && !seen.contains(&s) => "forward",
                    _ => continue,
                },
                _ => continue,
            };
            let span = self.tpd.span(n);
            self.warning_at(span, format!("{what} reference in refinement is deprecated"));
        }
    }

    /// `Ok` if `refined`, `parent` refined by term member `name`, adds that member, or refines
    /// the member of `parent` it names, one without a target name, with a type it already has or
    /// one that combines with its type (dotty's `infoMeet`), as seen from `parent` or from the
    /// `this` of refinement class `class`.
    pub fn refines_member(
        &mut self,
        class: SymbolId,
        parent: TypeId,
        refined: TypeId,
        name: &str,
    ) -> Result<(), Refusal> {
        let terms = self.refinable_terms(parent, name);
        for &m in &terms {
            if matches!(self.syms.completions.get(&m), Some(crate::symbols::Completion::Pending { .. })) {
                self.complete(m);
            }
        }
        if terms.iter().any(|&m| self.u.symbol(m).target.is_some()) {
            return Err(Refusal::gap("structural refinement of a member with a target name"));
        }
        let poly = matches!(self.u.ty(refined), Type::Refined(_, _, i) if self.u.poly(*i).is_some());
        let poly_function =
            name == names::nme::APPLY && self.u.is_class_named(parent, crate::defn::POLY_FUNCTION);
        if terms.is_empty() && poly && !poly_function {
            return Err(Refusal::gap("polymorphic refinement without a parent member"));
        }
        if terms.is_empty() || self.u.is_subtype(parent, refined) {
            return Ok(());
        }

        let name = self.u.intern_name(name);
        let this = crate::defn::owner_prefix(self.u, class);
        let narrows = terms.into_iter().any(|m| {
            [parent, this].into_iter().any(|from| {
                let seen = self.u.member_info(from, m);
                self.u.term_refinement_named(refined, name) == Some(seen)
                    || self.u.narrowing_refinement(refined, m, seen).is_some()
            })
        });
        narrows.then_some(()).ok_or(Refusal::gap("structural refinement unlike its existing member"))
    }

    /// Finds the term members `name` of `parent` a refinement refines: not its private ones, as
    /// `def o(x: String)` of `class C { private def o(x: String) = x; def o(x: Int): Any = x }`.
    fn refinable_terms(&mut self, parent: TypeId, name: &str) -> Vec<SymbolId> {
        let mut members = self.type_members(parent, name);
        members.retain(|&m| {
            let symbol = self.u.symbol(m);
            symbol.kind.is_term() && !symbol.flags.has(tasty::tags::PRIVATE)
        });
        members
    }

    /// Whether term refinement `name` of type `info` overloads a member: `parent` has a term
    /// member of that name, or `others`, the types of the refinements of that name beside it, has
    /// one with other erased parameters, as `{ def o(x: Int): Int }` of a class with
    /// `def o(x: Int)` and `def o(x: String)` (dotty's `member.isOverloaded` check of
    /// `typedRefinedTypeTree`).
    pub fn overloads_in_refinement(
        &mut self,
        parent: TypeId,
        (name, info): (&str, TypeId),
        others: &[TypeId],
    ) -> bool {
        let params = |u: &mut tasty::Universe, info, scala2| {
            u.info_signature(info, scala2).map_or_else(Vec::new, |(params, _)| params)
        };
        let want = params(self.u, info, false);
        if others.iter().any(|&other| params(self.u, other, false) != want) {
            return true;
        }
        let terms = self.refinable_terms(parent, name);
        terms.into_iter().any(|m| {
            self.complete(m);
            let (have, scala2) = (self.u.member_info(parent, m), self.u.erased_as_scala2(m));
            params(self.u, have, scala2) != want
        })
    }
}
