// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Class definitions: parents, constructor, members (dotty's `ClassCompleter`, `typedClassDef`).

use super::{Pt, Typer};
use crate::ctx::{Ctx, Level};
use crate::tpd::{self, TNodeId, Tree as T};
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
        self.u.completing_parents.push(cls);
        self.record_written_parents(cls, &t.parents, super_ctx);
        let parents = self.parent_types(cls, tree, &t.parents, super_ctx);
        let parents = self.adjust_synthetic_parents(cls, tree, parents);
        self.check_dynamics_enabled(rhs, &parents, ctx);
        self.u.completing_parents.pop();
        self.u.set_parents(cls, parents);
        self.add_late_child(cls, tree);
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
        self.check_member_classes(cls);
        self.check_enum_case_refs(&t.body);
        self.check_module_owner(cls, tree);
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
        if !self.ensure_correct_superclass(cls) {
            return self.unsupported(id, "class parent of a class whose base classes are being completed");
        }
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
        self.check_function_parents(cls, &parents, name_span);
        self.check_trait_inits(cls, &parents, name_span);
        self.check_parent_prefixes(cls, &parents);
        self.check_parent_param_refs(cls, &parents);
        self.check_trait_inheritance(cls, &parents);
        self.check_param_inits(cls, &parents);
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
        if self.report_cyclic_opaques(cls, name_span) {
            return self.error_tree(self.ast.span(id));
        }
        match self.deferred_given_impls(cls, ctx, cctx, self.ast.span(id)) {
            Ok(impls) => body.extend(impls),
            Err(what) => return self.unsupported_tree(self.ast.span(id).focus(), what),
        }
        let has_body = t.body.iter().any(|&s| !matches!(self.ast.tree(s), Tree::Empty));
        self.check_non_cyclic_inherited(cls, self.ast.span(id), has_body);
        self.check_derived_value_class(id, cls, &parents, &t.body);
        let (parents, body) = (self.tpd.list(&parents), self.tpd.list(&body));
        self.record_super_param_aliases(&tpd::Template { constr, parents, self_, body });
        self.check_realizable_bounds(cls, name_span);
        self.check_overrides(cls, self.ast.span(id));
        self.check_base_types(cls, name_span);
        self.check_parameterized_traits(cls, name_span);
        self.check_case_class_inheritance(cls, name_span);
        self.check_companion_name_clashes(cls, name_span);
        self.check_binary_name_clash(cls, name_span);
        self.report_cyclic_base_type(name_span);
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
        self.record_sealed_children(stats);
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
        crate::special::entered(self.u, owner, &name, Kind::Val).unwrap_or_else(|| {
            self.syms.define(self.u, self.names, &name, Kind::Val, owner, syntax::ast::flags::EMPTY)
        })
    }
}
