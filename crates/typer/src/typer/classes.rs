// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Class definitions: parents, constructor, members (dotty's `ClassCompleter`, `typedClassDef`).

use super::{Pt, Typer};
use crate::ctx::{Ctx, Level};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::flags::{PARAM_ACCESSOR, TYPE_PARAM};
use syntax::ast::{NodeId, Span, Tree};
use tasty::{Kind, SymbolId};

/// The parts of a template.
pub struct Template {
    pub constr: NodeId,
    pub parents: Vec<NodeId>,
    pub self_: Option<NodeId>,
    pub body: Vec<NodeId>,
}

impl Typer<'_> {
    fn template(&self, rhs: NodeId) -> Template {
        let Tree::Template { constr, parents_or_derived, self_, body, derived } = *self.ast.tree(rhs) else {
            unreachable!("a class definition's template")
        };
        let parents = self.ast.items(parents_or_derived);
        let parents = parents[..parents.len() - derived.unwrap_or(0) as usize].to_vec();
        Template { constr, parents, self_, body: self.ast.items(body).to_vec() }
    }

    pub fn class_ctx(&mut self, cls: SymbolId, ctx: Ctx) -> Ctx {
        let level = self.levels.push(Some(ctx.level), Level::Members(cls));
        Ctx { owner: cls, level, ..ctx }
    }

    /// Sets the parents of class `cls`, defined by `tree` with template `rhs`, and enters its
    /// constructor and members.
    pub fn complete_class(&mut self, cls: SymbolId, (tree, rhs): (NodeId, NodeId), ctx: Ctx) {
        let t = self.template(rhs);
        let cctx = self.class_ctx(cls, ctx);
        let params = t.body.iter().take_while(|&&s| match *self.ast.tree(s) {
            Tree::TypeDef { mods, .. } => self.ast.modifiers(mods).flags.is(TYPE_PARAM),
            Tree::ValDef { mods, .. } => self.ast.modifiers(mods).flags.is(PARAM_ACCESSOR),
            _ => false,
        });
        let params = params.count();
        self.index(&[&t.body[..params], &[t.constr], &t.body[params..]].concat(), cctx);
        if let Some(&ctor) = self.syms.by_tree.get(&t.constr) {
            self.syms.primary_ctors.insert(cls, ctor);
        }
        let super_ctx = self.super_call_ctx(t.constr, ctx);
        self.u.type_params(cls).into_iter().for_each(|p| self.complete(p));
        let parents = self.parent_types(cls, tree, &t.parents, super_ctx);
        self.check_parents(cls, rhs, &parents);
        let parents = self.adjust_synthetic_parents(cls, tree, parents);
        self.check_dynamics_enabled(rhs, &parents, ctx);
        self.u.set_parents(cls, parents);
        self.check_object_parent_assumed(cls, tree);
        if let Tree::Template { parents_or_derived, derived: Some(n), .. } = *self.ast.tree(rhs) {
            let items = self.ast.items(parents_or_derived);
            let derived = items[items.len() - n as usize..].to_vec();
            let companion = self.ast.attrs(tree).contains(syntax::ast::Attrs::DERIVES_OF_CLASS);
            self.enter_derived(cls, companion, &derived, cctx);
        }
        if let Some(s) = t.self_
            && !self.is_module_self(cls, s)
        {
            self.complete_self(cls, s, self.self_def_ctx(cls, ctx, cctx));
        }
        self.finalize_value_class(cls);
        self.check_member_classes(cls, rhs);
        self.check_enum_case_refs(&t.body);
        self.check_module_owner(cls, rhs);
        let no_inits = self.has_no_inits(&t.parents, &t.body);
        self.syms.no_inits.insert(cls, no_inits);
        if !no_inits {
            self.u.set_inits(cls);
        }
        self.set_stable_constructor(cls, t.constr);
        self.process_exports(cls, &t.body, cctx);
    }

    pub fn typed_class_def(&mut self, id: NodeId, ctx: Ctx) -> TNodeId {
        let Tree::TypeDef { name, rhs, .. } = *self.ast.tree(id) else { unreachable!() };
        let Tree::Template { .. } = self.ast.tree(rhs) else {
            return self.unsupported(id, "type definition");
        };
        let cls = self.syms.by_tree[&id];
        self.complete(cls);
        self.ensure_self(cls);
        let name_span = Span::at(self.ast.span(id).point());
        if let Err(what) = self.check_parent_selves(cls, name_span) {
            return self.unsupported(id, what);
        }
        if self.defines_enum_ordinal(cls) {
            return self.unsupported(id, "enum class with its own ordinal");
        }
        let ctor = self.syms.primary_ctors.get(&cls).copied();
        if self.u.symbol(cls).flags.has(tasty::tags::CASE)
            && let Some(c) = ctor
        {
            self.complete(c);
            let info = self.u.info(c);
            let first = self.u.param_clauses(info).into_iter().next();
            let elems = first.map(|(_, ps)| ps).unwrap_or_default();
            if elems.iter().any(|&t| self.is_context_function_type(t)) {
                return self.unsupported(id, "case class element of a context function type");
            }
        }
        let t = self.template(rhs);
        let cctx = self.class_ctx(cls, ctx);
        let constr = self.typed(t.constr, Pt::Any, cctx);
        let parents = self.parent_trees(cls, &t, ctx, name_span);
        if let Some(what) = self.java_enum_problem(cls, &parents, self.ast.span(id)) {
            return self.unsupported(id, what);
        }
        self.check_trait_inits(cls, &parents, name_span);
        self.check_parent_prefixes(cls, &parents);
        let self_ = t.self_.map(|s| match self.is_module_self(cls, s) {
            true => self.typed(s, Pt::Any, ctx),
            false => self.typed_self(s, self.self_def_ctx(cls, ctx, cctx)),
        });
        if self.check_classes_on_self(cls) {
            return self.error_tree(self.ast.span(id));
        }
        let (body, dummy) = self.typed_template_stats(cls, &t.body, cctx);
        let body = [self.bean_accessors(&body, cctx), body].concat();
        let mut body = self.with_inline_members(cls, body, cctx);
        body.extend(self.parent_refinement_defs(cls, self.ast.span(rhs)));
        match self.deferred_given_impls(cls, ctx, cctx, self.ast.span(id)) {
            Ok(impls) => body.extend(impls),
            Err(what) => return self.unsupported(id, what),
        }
        self.check_derived_value_class(id, cls, &parents, &t.body);
        self.check_overrides(cls, self.ast.span(id));
        self.check_base_types(cls, name_span);
        self.check_parameterized_traits(cls, name_span);
        self.report_cyclic_base_type(name_span);
        let parents = self.tpd.list(&parents);
        let body = self.tpd.list(&body);
        let template = T::Template { constr, parents, self_, body };
        let template = self.tpd.node(template, self.ast.span(rhs), None, Some(dummy.unwrap_or(cls)));
        self.tpd.node(T::TypeDef { name, rhs: template }, self.ast.span(id), None, Some(cls))
    }

    /// The statements of class `cls`'s body and the class's local dummy, which owns the
    /// expressions, if it has any.
    fn typed_template_stats(
        &mut self,
        cls: SymbolId,
        stats: &[NodeId],
        mut ctx: Ctx,
    ) -> (Vec<TNodeId>, Option<SymbolId>) {
        let mut dummy = None;
        let mut out = Vec::new();
        let mut ctxs = Vec::new();
        for s in self.without_clashing_synthetics(cls, stats) {
            let stat_ctx = match self.ast.tree(s) {
                Tree::Empty => continue,
                Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Import { .. } => ctx,
                Tree::Export { .. } => {
                    out.extend(self.typed_export(s, ctx));
                    continue;
                }
                _ => {
                    let d = *dummy.get_or_insert_with(|| self.local_dummy(cls));
                    ctx.with_owner(d)
                }
            };
            out.push(self.typed_stat(s, stat_ctx));
            ctxs.push(stat_ctx);
            ctx = self.after_stat(s, ctx);
        }
        self.finalize_derived(&out, &ctxs);
        (out, dummy)
    }

    /// The owner of the expressions in `owner` that belong to no member of it (dotty's
    /// `newLocalDummy`), defined if no one has.
    pub fn local_dummy(&mut self, owner: SymbolId) -> SymbolId {
        let name = format!("<local {}>", self.u.symbol(owner).name);
        crate::special::entered(self.u, owner, &name, Kind::Val)
            .unwrap_or_else(|| self.syms.define(self.u, &name, Kind::Val, owner, syntax::ast::flags::EMPTY))
    }

    /// Whether script class `c` may have members its declarations lack: one its self type
    /// declares, or one an export clause in it defines, or would if it were not refused.
    pub fn has_undeclared_members(&self, c: SymbolId) -> bool {
        let tree = self.syms.def_trees.get(&c).filter(|&t| self.syms.by_tree.get(t) == Some(&c));
        let Some(&tree) = tree else { return false };
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(tree) else { return false };
        let Tree::Template { self_, .. } = *self.ast.tree(rhs) else { return false };
        self_.is_some_and(|s| !self.is_module_self(c, s))
            || self.ast.exists_subtree(rhs, &|ast, n| matches!(ast.tree(n), Tree::Export { .. }))
    }

    /// Whether self definition `s` of class `cls` is the `_: O.type` desugaring gives an object's
    /// class.
    fn is_module_self(&self, cls: SymbolId, s: NodeId) -> bool {
        self.u.is_module_class(cls)
            && matches!(*self.ast.tree(s), Tree::ValDef { name, tpt, .. }
                if self.text(name.name) == nme::WILDCARD && matches!(self.ast.tree(tpt), Tree::SingletonTypeTree { .. }))
    }
}
