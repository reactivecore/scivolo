// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Anonymous classes `new P { body }`, typed as `{ final class $anon extends P { body }; new
//! $anon() }` (dotty's `typedNew` of a template).

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::flags as f;
use syntax::ast::modifiers::Modifiers;
use syntax::ast::{NodeId, Span, TName, Tree};
use syntax::config::Features;
use tasty::tags::FINAL;
use tasty::{NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// `new` of template `template` at `id`, against `pt`.
    pub fn typed_anon_class(&mut self, id: NodeId, template: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        let span = self.ast.span(id);
        let start = Span::synthetic(span.start(), span.start());
        if let Tree::Template { constr, .. } = *self.ast.tree(template)
            && let Tree::DefDef { paramss, .. } = *self.ast.tree(constr)
            && self.ast.clause_items(paramss).is_empty()
        {
            let empty = self.ast.list(&[]);
            let clauses = self.ast.clauses(&[empty]);
            if let Tree::DefDef { paramss, .. } = &mut self.ast.get_mut(constr).tree {
                *paramss = clauses;
            }
        }
        if let Tree::Template { constr, parents_or_derived, .. } = *self.ast.tree(template)
            && self.ast.items(parents_or_derived).is_empty()
            && let Pt::Type(p) = pt
            && let Some(parent) = self.parent_from_pt(p, ctx)
        {
            let at = self.ast.span(constr).start();
            let tpt = self.type_tree(parent, Span::synthetic(at, at), false);
            let parent = self.spliced(tpt);
            let parents = self.ast.list(&[parent]);
            if let Tree::Template { parents_or_derived, .. } = &mut self.ast.get_mut(template).tree {
                *parents_or_derived = parents;
            }
        }
        if let Pt::Type(p) = pt {
            self.infer_parent_args(template, p, ctx);
        }
        let name = TName { name: self.name(nme::ANON_CLASS), is_type: true };
        if let Tree::Template { self_: Some(s), .. } = *self.ast.tree(template)
            && let Tree::ValDef { tpt, .. } = *self.ast.tree(s)
            && matches!(self.ast.tree(tpt), Tree::TypeTree)
        {
            let class_ref = self.ast.node(Tree::Ident { name });
            self.ast.with_span(class_ref, start);
            if let Tree::ValDef { tpt, .. } = &mut self.ast.get_mut(s).tree {
                *tpt = class_ref;
            }
        }
        let mods = self.ast.mods(Modifiers::with_flags(f::FINAL.or(f::SYNTHETIC)));
        let class = self.ast.node(Tree::TypeDef { name, rhs: template, mods });
        let template_span = self.ast.span(template);
        self.ast.with_span(class, Span::synthetic(template_span.start(), template_span.end()));
        let ident = self.ast.node(Tree::Ident { name });
        self.ast.with_span(ident, start);
        let new = self.ast.node(Tree::New { tpt: ident });
        self.ast.with_span(new, start);
        let init = TName { name: self.name(nme::CONSTRUCTOR), is_type: false };
        let select = self.ast.node(Tree::Select { qualifier: new, name: init });
        self.ast.with_span(select, start);
        let args = self.ast.list(&[]);
        let apply = self.ast.node(Tree::Apply { fun: select, args });
        self.ast.with_span(apply, span);
        let stats = self.ast.list(&[class]);
        let block = self.ast.node(Tree::Block { stats, expr: Some(apply) });
        self.ast.with_span(block, span);
        let open = |s: &mut Self, p: TypeId| {
            let mut p = s.zonk(p);
            while let Some((a, _)) = s.u.annotated(p) {
                p = a;
            }
            let var = |s: &Self, t: TypeId| s.u.var(t).is_some();
            match *s.u.ty(p) {
                Type::Or(a, b, _) => var(s, a) || var(s, b),
                _ => var(s, p),
            }
        };
        let block_pt = match pt {
            Pt::Type(p) if open(self, p) => Pt::Any,
            _ => pt,
        };
        self.typed_block(block, stats, Some(apply), block_pt, ctx)
    }

    /// Each parent of `template` that names a type constructor, applied to the arguments that
    /// make it conform to `pt`, as `new EntryIterator { … }` against `Iterator[(K, V)]` (dotty's
    /// `inferTypeParams`); unchanged if they are not fully defined.
    fn infer_parent_args(&mut self, template: NodeId, pt: TypeId, ctx: Ctx) {
        let Tree::Template { parents_or_derived, .. } = *self.ast.tree(template) else { return };
        let Some(pt_class) = self.u.class_symbol(pt) else { return };
        let mut parents = self.ast.items(parents_or_derived).to_vec();
        let mut changed = false;
        for p in parents.iter_mut() {
            if !matches!(self.ast.tree(*p), Tree::Ident { .. } | Tree::Select { .. }) {
                continue;
            }
            let typed = self.typed_type(*p, ctx);
            let tpe = self.tpd.tpe(typed);
            let Some(class) = self.u.class_symbol(tpe).filter(|_| self.type_arity(tpe) > 0) else { continue };
            let applied = match class == pt_class {
                true => self.u.base_type(pt, pt_class).and_then(|b| self.fully_defined(b).ok()),
                false => self.parent_conforming(class, tpe, pt),
            };
            let Some(applied) = applied else { continue };
            let Some(args) = self.u.applied(applied).map(|(_, args)| args.to_vec()) else { continue };
            let span = self.ast.span(*p);
            let Ok(lambda) = self.eta_expanded(class, tpe) else { continue };
            let typed = match *self.tpd.tree(typed) {
                T::Ident { name } => {
                    self.tpd.node(T::Ident { name }, self.tpd.span(typed), Some(lambda), None)
                }
                _ => typed,
            };
            let args: Vec<TNodeId> = args.iter().map(|&a| self.type_tree(a, span, true)).collect();
            let args = self.tpd.list(&args);
            let tpt = self.tpd.node(
                T::AppliedTypeTree { tpt: typed, args },
                span.to_synthetic(),
                Some(applied),
                None,
            );
            *p = self.spliced(tpt);
            changed = true;
        }
        if changed {
            let parents = self.ast.list(&parents);
            if let Tree::Template { parents_or_derived, .. } = &mut self.ast.get_mut(template).tree {
                *parents_or_derived = parents;
            }
        }
    }

    /// Type constructor `tycon` of class `class` applied to fresh type variables constrained to
    /// conform to `pt`, fully defined; none if a type parameter is bounded or the application
    /// does not conform.
    fn parent_conforming(&mut self, class: SymbolId, tycon: TypeId, pt: TypeId) -> Option<TypeId> {
        let params = self.u.type_params(class);
        let unbounded = params.iter().all(|&p| {
            let info = self.u.info(p);
            let (lo, hi, arity) = self.bounds_of(info);
            lo.is_none_or(|lo| lo == NOTHING) && arity == 0 && self.is_exactly_any(hi)
        });
        if !unbounded {
            return None;
        }
        let before = self.constraint.attempt();
        let vars: Vec<TypeId> = params.iter().map(|_| self.constraint.fresh(self.u)).collect();
        let applied = self.u.intern_applied(tycon, &vars);
        let defined = self.conforms(applied, pt).then(|| self.fully_defined(applied).ok()).flatten();
        if defined.is_none() {
            self.constraint.abandon(before);
        }
        defined
    }

    /// Expected type `pt` as the parent of an anonymous class without parents: fully defined,
    /// free of skolems, a class reference, refined under `experimental.modularity`, to a class
    /// that is not final and not `Any` or `AnyVal`.
    fn parent_from_pt(&mut self, pt: TypeId, ctx: Ctx) -> Option<TypeId> {
        let pt = self.fully_defined(pt).ok()?;
        if super::deskolemize::has_skolem(self.u, pt) {
            return None;
        }
        let mut base = self.u.dealias(pt);
        let refinement_ok = self.feature_enabled(Features::MODULARITY, "experimental.modularity", ctx);
        while refinement_ok && let Type::Refined(parent, ..) = *self.u.ty(base) {
            base = self.u.dealias(parent);
        }
        let tycon = self.u.applied(base).map_or(base, |(tycon, _)| tycon);
        if !matches!(self.u.ty(tycon), Type::Sym(..) | Type::TypeRef(..)) {
            return None;
        }
        let class = self.u.class_symbol(base)?;
        let b = self.u.defn();
        let top = class == b.any || Some(class) == b.any_val;
        (self.u.symbol(class).kind == tasty::Kind::Class && !self.u.symbol(class).flags.has(FINAL) && !top)
            .then_some(pt)
    }
}
