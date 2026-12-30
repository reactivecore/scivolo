// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Deferred givens: `given T = deferred` in a trait, abstract, and its implementation found by
//! implicit search in each class that inherits it first (dotty's `implementDeferredGivens`).

use super::{Refusal, Typer};
use crate::ctx::{Ctx, Level};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::flags::{self as f, FlagSet};
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::tags::{GIVEN, HASDEFAULT};
use tasty::{Kind, SymbolId, Type};

impl Typer<'_> {
    /// The flags a value definition with flags `flags` and right-hand side `rhs` in `ctx` adds:
    /// `DEFERRED` without `rhs`, those of a deferred given for `deferred` of a given in a trait.
    pub fn val_deferred_flags(&self, rhs: Option<NodeId>, flags: FlagSet, ctx: Ctx) -> FlagSet {
        let Some(rhs) = rhs else {
            let param = flags.is_one_of(f::TERM_PARAM.or(f::PARAM_ACCESSOR));
            return if param { f::EMPTY } else { f::DEFERRED };
        };
        let name = match *self.ast.tree(rhs) {
            Tree::Ident { name } | Tree::Select { name, .. } => Some(self.text(name.name)),
            _ => None,
        };
        match name == Some(names::nme::DEFERRED) && flags.is(f::GIVEN) && self.u.is_trait(ctx.owner) {
            true => f::DEFERRED_GIVEN_FLAGS,
            false => f::EMPTY,
        }
    }

    /// Right-hand side `rhs` of value `sym` in `ctx`, none for a deferred given; `None` if `rhs`
    /// of a deferred given is not `scala.compiletime.deferred`.
    pub fn non_deferred_rhs(
        &mut self,
        sym: Option<SymbolId>,
        rhs: Option<NodeId>,
        ctx: Ctx,
    ) -> Option<Option<NodeId>> {
        let Some(r) = rhs.filter(|_| sym.is_some_and(|s| self.is_deferred_given(s))) else {
            return Some(rhs);
        };
        self.is_compiletime_deferred(r, ctx).then_some(None)
    }

    /// Whether `rhs` in `ctx` refers to `scala.compiletime.deferred`, by its name or as a member
    /// of `compiletime` or `scala.compiletime`.
    fn is_compiletime_deferred(&mut self, rhs: NodeId, ctx: Ctx) -> bool {
        let (name, prefix) = match *self.ast.tree(rhs) {
            Tree::Ident { name } => (name, "scala.compiletime."),
            Tree::Select { qualifier, .. } => match *self.ast.tree(qualifier) {
                Tree::Ident { name } => (name, "scala.compiletime"),
                Tree::Select { qualifier: q, name } if self.text(name.name) == "compiletime" => {
                    let Tree::Ident { name } = *self.ast.tree(q) else { return false };
                    return self.text(name.name) == "scala";
                }
                _ => return false,
            },
            _ => return false,
        };
        let text = self.text(name.name).to_owned();
        let Ok(Some(found)) = self.find_ref(&text, false, ctx) else { return false };
        found.syms.iter().any(|&s| self.u.full_name(s).starts_with(prefix))
    }

    /// Whether `s` is a deferred given, not a parameter.
    pub fn is_deferred_given(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        sym.kind == Kind::Val && sym.flags.has(GIVEN) && sym.flags.has(HASDEFAULT) && self.u.is_deferred(s)
    }

    /// The definitions implementing the deferred givens class `cls` inherits and its superclass
    /// does not, searched in `ctx`, outside the class, and the class's given parameters; those of
    /// a base class before those of its subclasses, as dotty's member names list them.
    pub fn deferred_given_impls(
        &mut self,
        cls: SymbolId,
        ctx: Ctx,
        cctx: Ctx,
        span: Span,
    ) -> Result<Vec<TNodeId>, Refusal> {
        if self.u.is_trait(cls) {
            return Ok(Vec::new());
        }
        let parents = self.u.parents(cls);
        let superclass =
            parents.first().and_then(|&p| self.u.class_symbol(p)).filter(|&s| !self.u.is_trait(s));
        let inherited = superclass.map(|s| self.u.linearization(s)).unwrap_or_default();
        let mut found: Vec<(String, SymbolId, usize)> = Vec::new();
        let bases = self.u.linearization(cls);
        for (i, &base) in bases.iter().enumerate().skip(1).filter(|(_, b)| !inherited.contains(b)) {
            for dcl in self.u.decls(base).unwrap_or_default() {
                if self.u.symbol(dcl).kind == Kind::Val && self.syms.flags_of(dcl).is(f::GIVEN) {
                    self.complete_declared(dcl);
                }
                let name = self.u.symbol(dcl).name.clone();
                if !self.is_deferred_given(dcl) || self.has_value_named(&bases, &name) {
                    continue;
                }
                match found.iter_mut().find(|(n, ..)| *n == name) {
                    Some((.., first)) => *first = i,
                    None => found.push((name, dcl, i)),
                }
            }
        }
        found.sort_by_key(|&(.., first)| std::cmp::Reverse(first));
        let mut impls = Vec::new();
        for (_, dcl, _) in found {
            impls.extend(self.deferred_given_impl(cls, dcl, (ctx, cctx), span)?);
        }
        Ok(impls)
    }

    fn deferred_given_impl(
        &mut self,
        cls: SymbolId,
        dcl: SymbolId,
        (ctx, cctx): (Ctx, Ctx),
        span: Span,
    ) -> Result<Option<TNodeId>, Refusal> {
        let owner = self.u.symbol(dcl).owner.ok_or(Refusal::gap("deferred given"))?;
        let target = self.seen_from_class(dcl, cls);
        let accessors: Vec<(String, SymbolId)> = (self.u.decls(cls).unwrap_or_default().into_iter())
            .filter(|&a| self.syms.flags_of(a).is_all_of(f::PARAM_ACCESSOR.or(f::GIVEN)))
            .map(|a| (self.u.symbol(a).name.clone(), a))
            .collect();
        let ids: Vec<SymbolId> = accessors.iter().map(|&(_, a)| a).collect();
        let level = self.levels.push(Some(ctx.level), Level::Scope(accessors));
        let search = Ctx { level, owner: cls, ..ctx };
        let at = span.start_pos().to_synthetic();
        let rhs = self.implicit_arg(target, at, search, 0)?;
        let name = self.u.symbol(dcl).name.clone();
        if self.is_member_ref(rhs, cls, &name) {
            let (d, o) = (self.u.symbol(dcl).name.clone(), self.syms.described(self.u, owner));
            let msg = format!(
                "Inferred implementation of the deferred given instance {d} in {o} is self-recursive.\nAn implementing given needs to be written explicitly."
            );
            self.error_at(span, msg);
            return Ok(None);
        }
        self.anchor_params(rhs, &ids, cls, cctx);
        let flags = self.syms.flags.get(&dcl).ok_or(Refusal::gap("deferred given of a library trait"))?;
        let flags = flags.and_not(f::HAS_DEFAULT.or(f::DEFERRED)).or(f::FINAL).or(f::OVERRIDE);
        let sym = self.syms.define(self.u, self.names, &name, Kind::Val, cls, flags);
        self.u.set_info(sym, target);
        let tpt = self.type_tree(target, at, false);
        let name = TName { name: self.name(&name), is_type: false };
        Ok(Some(self.tpd.node(T::ValDef { name, tpt, rhs: Some(rhs) }, at, None, Some(sym))))
    }

    /// Whether one of `bases` declares a concrete value `name`.
    fn has_value_named(&mut self, bases: &[SymbolId], name: &str) -> bool {
        bases.iter().any(|&b| {
            let decls = self.u.decls_named(b, name);
            decls.into_iter().any(|m| self.u.symbol(m).kind == Kind::Val && !self.u.is_deferred(m))
        })
    }

    /// Whether `t`'s type refers to a value named `name` through a prefix of class `cls`.
    fn is_member_ref(&mut self, t: TNodeId, cls: SymbolId, name: &str) -> bool {
        let tpe = self.tpd.tpe(t);
        let Some((Some(prefix), s)) = self.u.sym_ref(tpe) else { return false };
        let prefix_class = match self.u.this_of(prefix) {
            Some(c) => self.u.class_symbol(c),
            None => {
                let widened = self.u.widen(prefix);
                self.u.class_symbol(widened)
            }
        };
        prefix_class == Some(cls) && self.u.symbol(s).name == name && self.u.symbol(s).kind != Kind::Def
    }

    /// `tree` with its references to the parameter accessors `ids` of class `cls` as selections
    /// of `this` in the class's context `cctx`.
    fn anchor_params(&mut self, tree: TNodeId, ids: &[SymbolId], cls: SymbolId, cctx: Ctx) {
        if let T::Ident { name } = *self.tpd.tree(tree)
            && let Some(s) = self.tpd.sym(tree).filter(|s| ids.contains(s))
        {
            let class = crate::defn::type_ref(self.u, cls);
            let this = self.u.intern_type(Type::This(class));
            let tpe = self.u.intern_type(Type::Sym(Some(this), s));
            let span = self.tpd.span(tree);
            let select = self.this_select(span, name, tpe, s, cctx);
            let node = self.tpd.get(select);
            let (new, tpe, sym) = (node.tree.clone(), node.tpe, node.sym);
            let node = self.tpd.get_mut(tree);
            (node.tree, node.tpe, node.sym) = (new, tpe, sym);
            return;
        }
        for c in self.tpd.children(tree) {
            self.anchor_params(c, ids, cls, cctx);
        }
    }
}
