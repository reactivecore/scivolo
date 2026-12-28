// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The members of refined type trees, definitions in a synthetic `<refinement>` class (dotty's
//! `refinedTypeToClass`, `typedRefinedTypeTree`).

use super::{Refusal, Typer};
use crate::ctx::{Ctx, Level};
use crate::tpd::TNodeId;
use syntax::ast::flags::{self as f, GIVEN, IMPLICIT, MUTABLE};
use syntax::ast::{NodeId, Tree};
use syntax::diag::{Diagnostic, Level as DiagLevel};
use tasty::{Kind, NameId, SymbolId, Type, TypeId};

/// The refusal of a structural refinement with type parameters.
const POLYMORPHIC: Refusal = Refusal::gap("polymorphic structural refinement");
/// The refusal of a structural refinement whose type the typer refused.
const UNSUPPORTED_TYPE: Refusal = Refusal::gap("structural refinement of an unsupported type");

/// A refinement: its name, its info and its typed definition.
pub type Refinement = (String, TypeId, TNodeId);

impl Typer<'_> {
    /// The class the members of a refined type tree typed in `ctx` belong to.
    pub fn refinement_class(&mut self, ctx: Ctx) -> SymbolId {
        let class = self.syms.define(
            self.u,
            self.names,
            names::nme::REFINE_CLASS,
            Kind::Class,
            ctx.owner,
            f::SYNTHETIC,
        );
        self.u.unenter(class);
        class
    }

    /// Term refinement `r`, a member of `class`: a value's type, a parameterless method's
    /// by-name result, a method type as its info; `Err` for one that is not a plain value or
    /// method.
    pub fn term_refinement(&mut self, class: SymbolId, r: NodeId, ctx: Ctx) -> Result<Refinement, Refusal> {
        let (name, clauses, tpt, mods) = match *self.ast.tree(r) {
            Tree::ValDef { name, tpt, mods, .. } => (name, None, tpt, mods),
            Tree::DefDef { name, paramss, tpt, mods, .. } => (name, Some(paramss), tpt, mods),
            _ => return Err(Refusal::gap("structural refinement")),
        };
        let flags = self.ast.modifiers(mods).flags;
        if flags.is_one_of(MUTABLE.or(GIVEN).or(IMPLICIT)) {
            return Err(Refusal::gap("structural refinement with modifiers"));
        }
        let text = self.text(name.name).to_owned();
        let (kind, flags) = match clauses {
            Some(_) => (Kind::Def, flags.or(f::METHOD)),
            None => (Kind::Val, flags),
        };
        let sym = self.syms.define(self.u, self.names, &text, kind, class, flags.to_term_flags());
        let mut mctx = Ctx { owner: sym, ..ctx };
        let mut clause_trees = Vec::new();
        let mut clause_params = Vec::new();
        let mut value_clauses = clauses.map(|c| self.ast.clause_items(c).to_vec()).unwrap_or_default();
        let mut tparams = Vec::new();
        if let Some(&first) = value_clauses.first()
            && self
                .ast
                .items(first)
                .first()
                .is_some_and(|&p| matches!(self.ast.tree(p), Tree::TypeDef { .. }))
        {
            let (syms, lctx) = self.poly_type_params(first, sym, mctx).map_err(|_| POLYMORPHIC)?;
            mctx = Ctx { owner: sym, ..lctx };
            let items = self.ast.items(first).to_vec();
            clause_trees.push(items.into_iter().map(|p| self.typed_type_def(p, mctx)).collect());
            tparams = syms;
            value_clauses.remove(0);
        }
        for clause in value_clauses {
            let (mut trees, mut params, mut kind) = (Vec::new(), Vec::new(), (false, false));
            let mut syms = Vec::new();
            for p in self.ast.items(clause).to_vec() {
                let Tree::ValDef { name, tpt, mods, .. } = *self.ast.tree(p) else {
                    return Err(POLYMORPHIC);
                };
                let pflags = self.ast.modifiers(mods).flags;
                kind = (pflags.is_one_of(GIVEN.or(IMPLICIT)), pflags.is(GIVEN));
                let typed = self.typed_type(tpt, mctx);
                let tpe = self.tpd.tpe(typed);
                if matches!(self.u.ty(tpe), Type::Error) && !self.reported_within(tpt) {
                    return Err(UNSUPPORTED_TYPE);
                }
                let ptext = self.text(name.name).to_owned();
                let psym = self.syms.define(
                    self.u,
                    self.names,
                    &ptext,
                    Kind::Param,
                    sym,
                    pflags.or(f::TERM_PARAM).to_term_flags(),
                );
                let seq = self.u.annotated(tpe).filter(|_| self.repeated_elem(tpe).is_some());
                if seq.is_some() {
                    self.syms.repeated_params.insert(psym, tpe);
                }
                self.u.set_info(psym, seq.map_or(tpe, |(seq, _)| seq));
                let level = self.levels.push(Some(mctx.level), Level::Scope(vec![(ptext.clone(), psym)]));
                mctx = Ctx { level, ..mctx };
                let pspan = self.ast.span(p);
                trees.push(self.build().val_def(psym, typed, None, pspan));
                params.push((self.u.intern_name(&ptext), self.with_repeated_param_class(tpe)));
                syms.push(psym);
            }
            clause_trees.push(trees);
            clause_params.push(((syms, params), kind));
        }
        let result = self.typed_type(tpt, mctx);
        let mut info = self.tpd.tpe(result);
        if matches!(self.u.ty(info), Type::Error) && !self.reported_within(tpt) {
            return Err(UNSUPPORTED_TYPE);
        }
        match clauses {
            Some(_) if clause_params.is_empty() && tparams.is_empty() => {
                info = self.u.intern_type(Type::ByName(info))
            }
            _ => {
                for ((syms, mut params), (implicit, contextual)) in clause_params.into_iter().rev() {
                    let binder = self.u.fresh_binder();
                    for (_, tpe) in &mut params {
                        *tpe = self.value_param_refs(*tpe, &syms, binder);
                    }
                    let result = self.value_param_refs(info, &syms, binder);
                    info = self.u.intern_method(binder, &params, result, implicit, contextual);
                }
            }
        }
        if !tparams.is_empty() {
            let binder = self.syms.fresh_binder();
            let params: Vec<(NameId, TypeId)> = tparams
                .iter()
                .map(|&p| {
                    let bounds = self.u.info(p);
                    (self.u.interned_name(p), self.param_refs(bounds, &tparams, binder))
                })
                .collect();
            let result = self.param_refs(info, &tparams, binder);
            info = self.u.intern_poly(binder, &params, result);
        }
        self.u.set_info(sym, info);
        let span = self.ast.span(r);
        let tree = match clauses {
            Some(_) => {
                let refs: Vec<&[TNodeId]> = clause_trees.iter().map(Vec::as_slice).collect();
                self.build().def_def(sym, &refs, result, None, span)
            }
            None => self.build().val_def(sym, result, None, span),
        };
        Ok((text, info, tree))
    }

    /// Tells whether an error was reported within tree `id`.
    fn reported_within(&self, id: NodeId) -> bool {
        let span = self.ast.span(id);
        let within = |d: &Diagnostic| (span.start()..=span.end()).contains(&d.start);
        self.diags.items.iter().any(|d| d.level == DiagLevel::Error && within(d))
    }

    /// Completes the members of `t`'s class that the refinements of `pt`, dealiased, also of a side
    /// of an intersection, name, and for `t` or `pt` a type member `p.T`, the members `T` of the
    /// class of `p`.
    pub fn complete_refined_members(&mut self, t: TypeId, pt: TypeId) {
        let (mut names, mut rest) = (Vec::new(), vec![pt]);
        while let Some(r) = rest.pop() {
            let r = self.u.dealias(r);
            match *self.u.ty(r) {
                Type::Refined(parent, name, _) => {
                    names.push(name);
                    rest.push(parent);
                }
                Type::And(a, b) => rest.extend([a, b]),
                Type::Rec(_, parent) => rest.push(parent),
                _ => {}
            }
        }
        let class = names.first().and_then(|_| self.u.class_symbol(t));
        let mut wanted: Vec<(SymbolId, String)> =
            names.into_iter().filter_map(|n| Some((class?, self.u.name(n).to_owned()))).collect();
        for side in [t, pt] {
            if let Some((Some(p), s)) = self.u.sym_ref(side)
                && self.u.symbol(s).kind == Kind::Type
            {
                let widened = self.u.widen(p);
                if let Some(c) = self.u.class_symbol(widened) {
                    wanted.push((c, self.u.symbol(s).name.clone()));
                }
            }
        }
        for (class, name) in wanted {
            for m in self.u.member(class, &name) {
                self.complete(m);
            }
        }
    }
}
