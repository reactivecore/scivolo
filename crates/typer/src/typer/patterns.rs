// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Typed patterns, binds, variables and wildcards (dotty's `typedTyped`, `typedBind`).

use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree, flags::CASE, flags::GIVEN, modifiers::Modifiers};
use syntax::names::is_var_pattern_name;
use tasty::{Kind, Type, TypeId};

/// How many type aliases a pattern's type or a match-type reference is followed through at most.
pub const MAX_ALIAS_STEPS: usize = 8;

impl Typer<'_> {
    /// Types ascription `expr: tpt`; in a pattern one of any name but `_`, also a capitalized or
    /// back-quoted one as `` `type`: Int ``, binds it as `name @ (_: tpt)`.
    pub fn typed_typed(&mut self, id: NodeId, expr: NodeId, tpt: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        if ctx.mode.is(Mode::PATTERN)
            && let Tree::Ident { name } = *self.ast.tree(expr)
            && ![nme::WILDCARD, nme::WILDCARD_STAR].contains(&self.text(name.name))
        {
            let (outer, inner) = (self.ast.span(id), self.ast.span(tpt));
            let parens = outer.end().saturating_sub(inner.end());
            let start = inner.start().saturating_sub(parens);
            let wild = TName { name: self.name(nme::WILDCARD), is_type: false };
            let wild = self.ast.node(Tree::Ident { name: wild });
            self.ast.with_span(wild, Span::at(start));
            let typed = self.ast.node(Tree::Typed { expr: wild, tpt });
            self.ast.with_span(typed, Span::synthetic(start, outer.end()));
            self.move_typed_pattern_start(id, typed);
            let mods = self.ast.mods(Modifiers::default());
            let bind = self.ast.node(Tree::Bind { name, body: typed, mods });
            self.ast.with_span(bind, self.ast.span(id));
            return self.typed(bind, pt, ctx);
        }
        let (pattern, component) = (ctx.mode.is(Mode::PATTERN), self.pattern.component.take());
        let tpt_id = tpt;
        let mode = if pattern { Mode::PATTERN_TYPE } else { ctx.mode.within(Mode::QUOTED_PATTERN) };
        let tpt = self.typed_type(tpt, ctx.with_mode(mode));
        if pattern {
            self.shared_trees.pattern_tpts.insert(tpt_id, tpt);
            self.check_simple_kinded_tree(tpt, tpt_id);
        }
        let tpe = self.bounded_pattern_type(tpt, pattern, pt, ctx);
        let value = component.map_or(pt, |c| Pt::Type(c.type_for(tpe)));
        if pattern && !self.is_testable_type(tpe) && !self.is_error(tpt) {
            match self.try_with_type_test(id, expr, tpt_id, tpe, pt, ctx) {
                Ok(Some(tagged)) => return tagged,
                Ok(None) if ctx.mode.is(Mode::INLINE_CASE) => {}
                Ok(None) if self.is_erased_test_type(tpe) => {
                    let span = self.typed_pattern_span(id);
                    self.warn_unchecked_pattern(value, (tpe, false), span, ctx);
                    self.check_untestable_pattern(tpe, span.start(), ctx);
                }
                Ok(None) => return self.unsupported(id, "type pattern needing a type test or type binding"),
                Err(what) => return self.unsupported(id, what),
            }
        } else if pattern && !self.is_error(tpt) {
            let span = self.typed_pattern_span(id);
            self.warn_unchecked_pattern(value, (tpe, false), span, ctx);
            self.check_reachable_type_test(value, tpe, span.start(), ctx);
        }
        if !pattern && crate::defn::referenced_class(self.u, tpe) == Some(self.defn.unit) {
            let span = self.ast.span(expr);
            self.unit_ascribed.insert((span.start(), span.end()));
        }
        let expr = match *self.ast.tree(expr) {
            Tree::Ident { name } if pattern && self.text(name.name) == nme::WILDCARD => {
                self.wildcard_pattern(expr, name, Pt::Type(tpe))
            }
            _ => self.typed(expr, Pt::Type(tpe), ctx),
        };
        let span = self.ast.span(id);
        let tpe = if pattern { self.simplified(tpe) } else { tpe };
        self.tpd.node(T::Typed { expr, tpt }, span, Some(tpe), None)
    }

    pub fn typed_bind(&mut self, id: NodeId, name: TName, body: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        let pt = match pt {
            Pt::Type(p) if !self.is_fully_defined(p) => match self.fully_defined_as(p, true) {
                Ok(p) => Pt::Type(p),
                Err(what) => return self.unsupported(id, what),
            },
            pt => pt,
        };
        let ref_or_literal = matches!(
            self.ast.tree(body),
            Tree::Ident { .. } | Tree::Select { .. } | Tree::Literal { .. } | Tree::Number { .. }
        );
        let named_tuple = matches!(pt, Pt::Type(p) if self.is_named_tuple_pattern(body, p));
        let given =
            matches!(*self.ast.tree(id), Tree::Bind { mods, .. } if self.ast.modifiers(mods).is(GIVEN));
        let given_tpt = match *self.ast.tree(body) {
            Tree::Typed { tpt, .. } if given => Some(tpt),
            _ => None,
        };
        self.record_typed_pattern_start(id, body);
        let body = self.typed(body, pt, ctx);
        let mut text = self.text(name.name).to_owned();
        if text == nme::WILDCARD
            && let Some(tpt) = given_tpt
        {
            text = syntax::desugar::given_type_name(self.ast, self.names, tpt);
        }
        if text == nme::WILDCARD {
            return body;
        }
        if !given && let Some(tagged) = self.bind_in_type_test(id, body, ctx) {
            return tagged;
        }
        let name = TName { name: self.name(&text), is_type: false };
        let body_tpe = self.tpd.tpe(body);
        let stable_or_literal = match *self.tpd.tree(body) {
            T::Ident { name } => self.text(name.name) != nme::WILDCARD,
            T::Select { .. } | T::Literal { .. } => true,
            _ => false,
        };
        let implicit = matches!(pt, Pt::Type(p) if Some(p) == self.syms.implicit_scrutinee);
        let info = match pt {
            _ if !ref_or_literal && self.is_error(body) => body_tpe,
            _ if implicit => body_tpe,
            Pt::Type(p) if stable_or_literal || named_tuple => p,
            Pt::Type(p) if self.binds_tuple_pt(body_tpe, p) => p,
            Pt::Type(p) if !self.is_bottom_type(p) && !self.bind_conforms(body_tpe, p) => {
                self.u.glb(body_tpe, p)
            }
            _ => body_tpe,
        };
        let flags = if implicit || given { CASE.or(GIVEN) } else { CASE };
        let flags = flags.to_term_flags();
        let sym = self.syms.define(self.u, self.names, &text, Kind::Val, ctx.owner, flags);
        self.defined_unique(name.name, sym, self.ast.span(id));
        self.u.set_info(sym, info);
        self.levels.enter(ctx.level, &text, sym);
        let tpe = self.u.intern_type(Type::Sym(None, sym));
        self.tpd.node(T::Bind { name, body }, self.ast.span(id), Some(tpe), Some(sym))
    }

    /// Whether a bind's pattern type `body` conforms to its expected type `pt`, the unit's
    /// classes they reach completed first.
    fn bind_conforms(&mut self, body: TypeId, pt: TypeId) -> bool {
        self.u.is_subtype(body, pt)
            || self.complete_reached_unit_classes(body, pt) && self.u.is_subtype(body, pt)
    }

    /// Whether `t` is `Nothing`, or `Null` without safe nulls (dotty's `isBottomType`).
    pub fn is_bottom_type(&mut self, t: TypeId) -> bool {
        let b = self.u.defn();
        let (nothing, null) = (b.nothing, b.null);
        let safe = self.u.null_mode().safe;
        matches!(self.u.class_symbol(t), Some(c) if c == nothing || c == null && !safe)
    }

    /// `t` with its aliases, also those of script symbols, followed; an opaque type stays.
    pub fn dealiased(&mut self, t: TypeId) -> TypeId {
        let mut t = self.u.dealias(t);
        for _ in 0..MAX_ALIAS_STEPS {
            let Some(s) = self.u.sym_of(t) else { break };
            if self.u.symbol(s).kind != Kind::Type || self.u.is_hidden_opaque(s) {
                break;
            }
            self.complete(s);
            let info = self.u.info(s);
            let Some(target) = self.u.type_alias(info) else { break };
            t = target;
        }
        t
    }

    /// Whether identifier `id` named `text` is a variable pattern: a lower-case name, not
    /// back-quoted.
    pub fn is_var_pattern(&self, id: NodeId, text: &str) -> bool {
        text != nme::WILDCARD
            && is_var_pattern_name(text)
            && !self.ast.attrs(id).contains(syntax::ast::Attrs::BACKQUOTED)
    }

    /// Variable pattern `x` as `x @ _` (dotty's `patternVar`).
    pub fn pattern_var(&mut self, id: NodeId, name: TName, pt: Pt, ctx: Ctx) -> TNodeId {
        let span = self.ast.span(id);
        let wild = TName { name: self.name(nme::WILDCARD), is_type: false };
        let wild = self.ast.node(Tree::Ident { name: wild });
        self.ast.with_span(wild, syntax::ast::Span::synthetic(span.start(), span.start()));
        let mods = self.ast.mods(Modifiers::default());
        let bind = self.ast.node(Tree::Bind { name, body: wild, mods });
        self.ast.with_span(bind, span);
        self.typed(bind, pt, ctx)
    }

    /// `_` as a pattern: of the expected type, with that type's class as its symbol.
    pub fn wildcard_pattern(&mut self, id: NodeId, name: TName, pt: Pt) -> TNodeId {
        let Pt::Type(tpe) = pt else { return self.unsupported(id, "wildcard without expected type") };
        let sym = match *self.u.ty(self.stripped(tpe)) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(p, name) => self.u.resolve(p, name, true),
            Type::TermRef(p, name) => self.u.resolve(p, name, false),
            Type::This(c) => self.u.class_symbol(c),
            _ => None,
        };
        let span = self.ast.span(id);
        self.tpd.node(T::Ident { name }, span, Some(tpe), sym)
    }
}
