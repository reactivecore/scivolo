// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Refined type trees (dotty's `typedRefinedTypeTree`), and
//! selections of members only a refinement has.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{List, NodeId, TName, Tree};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// `tpt { type X = … }`: the parent, `Object` if none, refined by each member in turn; a
    /// refinement of a member class other than by bounds refused.
    pub fn typed_refined_type(
        &mut self,
        id: NodeId,
        tpt: Option<NodeId>,
        refinements: List,
        ctx: Ctx,
    ) -> TNodeId {
        let items = self.ast.items(refinements).to_vec();
        let items = match self.expand_var_refinements(&items) {
            Ok(items) => items,
            Err(clash) => return self.unsupported(clash, "refinement beside a variable it defines"),
        };
        let span = self.ast.span(id);
        let parent = match tpt {
            Some(tpt) => {
                let parent = self.typed_type(tpt, ctx);
                if self.is_error(parent) {
                    return parent;
                }
                parent
            }
            None => {
                let at = items.first().map_or(span, |&r| self.ast.span(r)).start_pos();
                let object = self.u.class_ref("java.lang.Object");
                self.type_tree(object, at, false)
            }
        };
        let tpe = self.tpd.tpe(parent);
        if self.type_arity(tpe) > 0 {
            return self.unsupported(id, "refinement of a type constructor");
        }
        let class = self.refinement_class(ctx);
        let (mut tpe, ctx) = self.refinement_scope(class, tpe, &items, ctx);
        let mut members = Vec::new();
        for &r in &items {
            let Tree::TypeDef { name, rhs, .. } = *self.ast.tree(r) else {
                match self.term_refinement(class, r, ctx) {
                    Ok((name, info, tree)) => {
                        let n = self.u.intern_name(&name);
                        let refined = self.u.intern_type(Type::Refined(tpe, n, info));
                        let refines = self.refines_member(class, tpe, refined, &name);
                        if self.overloads_in_refinement(tpe, &name, info) {
                            let span = self.ast.span(r);
                            self.error_at(span, super::errors::overload_in_refinement());
                        } else if let Err(what) = refines {
                            return self.unsupported(r, what);
                        }
                        tpe = refined;
                        members.push(tree);
                    }
                    Err(what) => return self.unsupported(r, what),
                }
                continue;
            };
            if matches!(self.ast.tree(rhs), Tree::Template { .. }) {
                return self.unsupported(r, "higher-kinded refinement");
            }
            let text = self.text(name.name).to_owned();
            if !matches!(self.ast.tree(rhs), Tree::TypeBoundsTree { .. }) && self.refines_class(tpe, &text) {
                return self.unsupported(r, "refinement of a class member other than by bounds");
            }
            if self.type_members(tpe, &text).is_empty()
                && self.has_variant_params(rhs)
                && !self.is_mirror_type(tpe)
            {
                return self.unsupported(r, "new higher-kinded refinement with variances");
            }
            let (text, info, tree) = match self.type_refinement(r, ctx) {
                Ok(refinement) => refinement,
                Err(refused) => return refused,
            };
            let text = self.u.intern_name(&text);
            tpe = self.u.intern_type(Type::Refined(tpe, text, info));
            members.push(tree);
        }
        if let Some(r) = self.conflicting_refinement(&items) {
            return self.unsupported(r, "refinement with conflicting bounds");
        }

        let mut seen = Vec::new();
        for &m in &members {
            self.check_refinement_refs(m, class, &mut seen);
        }
        let refinements = self.tpd.list(&members);
        let tpe = self.closed_refinement(class, tpe);
        self.tpd.node(T::RefinedTypeTree { tpt: parent, refinements }, span, Some(tpe), None)
    }

    /// The selection of type `name` from `qual` of type `pre` by a refinement: if `pre` has no
    /// member `name` (`syms`) and was not `widened`, else a `NotAMember` error or a refusal; if
    /// all of `syms` are private and inaccessible from `ctx`, if a refinement has it (dotty's
    /// `findMember` excluding private members of the parent); `None` otherwise.
    pub fn refined_member(
        &mut self,
        id: NodeId,
        (qual, pre): (TNodeId, TypeId),
        name: TName,
        (syms, widened): (&[tasty::SymbolId], bool),
        ctx: Ctx,
    ) -> Option<TNodeId> {
        if !name.is_type {
            return None;
        }
        if syms.is_empty() {
            let refined = (!widened).then(|| self.refined_select(id, qual, pre, name))?;
            return Some(refined.unwrap_or_else(|| self.member_not_found(id, qual, name, ctx)));
        }
        let private = |t: &mut Self, s| {
            t.u.symbol(s).flags.has(tasty::tags::PRIVATE) && !t.is_accessible_from(s, Some(pre), ctx)
        };
        if !syms.iter().all(|&s| private(self, s)) {
            return None;
        }
        self.refined_select(id, qual, pre, name)
    }

    /// `qual.name` for a type member only a refinement of `qual`'s path type `pre` has (one of
    /// a library's refined types: `MirroredElemTypes` of a `Mirror.Of[T]`); `None` otherwise.
    pub fn refined_select(&mut self, id: NodeId, qual: TNodeId, pre: TypeId, name: TName) -> Option<TNodeId> {
        let stable = match *self.u.ty(pre) {
            Type::Sym(_, s) => !self.u.is_type_symbol(s),
            Type::This(_) | Type::TermRef(..) => true,
            Type::Refined(..) | Type::Rec(..) => {
                name.is_type && matches!(self.tpd.tree(qual), T::RefinedTypeTree { .. })
            }
            Type::Applied(..) => name.is_type && matches!(self.tpd.tree(qual), T::AppliedTypeTree { .. }),
            _ => false,
        };
        let text = self.text(name.name).to_owned();
        let text = self.u.intern_name(&text);
        if !stable || self.u.refinement_named(pre, text).is_none() {
            return None;
        }
        let tpe = self.u.intern_type(Type::TypeRef(pre, text));
        let span = self.ast.span(id);
        Some(self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), None))
    }

    /// Whether `t` is a refinement of `Mirror` or one of its subtraits, whose type members
    /// `MirroredType` and `MirroredElemTypes` exist only as refinements.
    fn is_mirror_type(&mut self, mut t: TypeId) -> bool {
        while let Type::Refined(parent, ..) = *self.u.ty(t) {
            t = parent;
        }
        self.u.class_symbol(t).is_some_and(|c| self.u.full_name(c).starts_with("scala.deriving.Mirror"))
    }

    /// Whether type lambda tree `rhs` has a covariant or contravariant type parameter.
    fn has_variant_params(&self, rhs: NodeId) -> bool {
        use syntax::ast::flags::{CONTRAVARIANT, COVARIANT};
        let Tree::LambdaTypeTree { tparams, .. } = *self.ast.tree(rhs) else { return false };
        self.ast.items(tparams).iter().any(|&p| {
            self.ast
                .mods_of(p)
                .is_some_and(|m| self.ast.modifiers(m).flags.is_one_of(COVARIANT.or(CONTRAVARIANT)))
        })
    }

    /// Whether `t` has a member class named `name`.
    fn refines_class(&mut self, t: TypeId, name: &str) -> bool {
        let members = self.type_members(t, name);
        members.into_iter().any(|m| self.u.symbol(m).kind == tasty::Kind::Class)
    }
}
