// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/core/Contexts.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Enclosing classes, whether a reference to their members can leave the prefix implicit
//! (dotty's `prefixIsElidable`), and `this` itself.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Span, TName};
use tasty::tags::{PARAMsetter, STATIC, TRAIT};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// The class enclosing `owner`, or `owner` itself if it is one.
    pub fn enclosing_class(&self, owner: SymbolId) -> Option<SymbolId> {
        let mut o = Some(owner);
        while let Some(s) = o {
            if self.u.symbol(s).kind == Kind::Class {
                return Some(s);
            }
            o = self.u.symbol(s).owner;
        }
        None
    }

    /// The class `this` refers to in `owner`: the enclosing class, or the class enclosing that
    /// one in its parent calls, which the primary constructor owns (dotty's `superCallContext`),
    /// never the refinement of a polymorphic function type (dotty's `qualifyingClass`).
    fn this_class(&mut self, owner: SymbolId) -> Option<SymbolId> {
        let mut o = Some(owner);
        while let Some(s) = o {
            if self.u.symbol(s).kind == Kind::Class && !self.is_poly_function_refinement(s) {
                return Some(s);
            }
            let sym = self.u.symbol(s);
            if let Some(c) = sym.owner
                && self.syms.primary_ctors.get(&c) == Some(&s)
            {
                return self.u.symbol(c).owner.and_then(|oc| self.enclosing_class(oc));
            }
            o = sym.owner;
        }
        None
    }

    pub fn is_param_or_accessor(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        match self.syms.flags.get(&s) {
            Some(flags) => flags.is(f::PARAM) || flags.is(f::PARAM_ACCESSOR),
            None => sym.kind == Kind::Param || sym.flags.has(PARAMsetter),
        }
    }

    /// Whether value `sym` found among `syms` is overloaded, the Scala methods without
    /// parameters it hides not counted (dotty's `MethodNotAMethodMatch` of member lookup).
    pub fn is_overloaded_value(&mut self, sym: SymbolId, syms: &[SymbolId]) -> bool {
        syms.iter().any(|&other| other != sym && !self.hides_method(sym, other))
    }

    /// Whether Scala value `value` matches Scala method `method` of empty parameter lists.
    fn hides_method(&mut self, value: SymbolId, method: SymbolId) -> bool {
        if self.u.is_java_defined(value) || self.u.is_java_defined(method) {
            return false;
        }
        let value_info = self.u.info(value);
        if matches!(self.u.ty(value_info), Type::Method { .. } | Type::Poly { .. }) {
            return false;
        }
        let mut t = self.u.info(method);
        let mut clauses = 0;
        while let Type::Method { params, result, .. } = *self.u.ty(t) {
            if !self.u.params_of(params).is_empty() {
                return false;
            }
            clauses += 1;
            t = result;
        }
        clauses > 0 && !matches!(self.u.ty(t), Type::Poly { .. })
    }

    /// Whether a reference of type `tpe` from `ctx` can be an identifier, its prefix implicit.
    pub fn prefix_is_elidable(&mut self, tpe: TypeId, ctx: Ctx) -> bool {
        let Some((prefix, sym)) = self.u.sym_ref(tpe) else { return true };
        if self.u.symbol(sym).flags.has(STATIC) {
            return true;
        }
        if self.u.is_type_symbol(sym) {
            return match prefix.map(|p| *self.u.ty(p)) {
                Some(Type::Sym(_, s)) => {
                    self.u.symbol(s).flags.has(tasty::tags::OBJECT) && self.is_static_term(s)
                }
                Some(Type::TermRef(..)) => false,
                _ => true,
            };
        }
        self.term_prefix_is_elidable(prefix, sym, ctx)
    }

    /// Whether a reference to term `sym` through `prefix` from `ctx` can be an identifier.
    pub fn term_prefix_is_elidable(&mut self, prefix: Option<TypeId>, sym: SymbolId, ctx: Ctx) -> bool {
        let Some(prefix) = prefix else { return true };
        match *self.u.ty(prefix) {
            Type::This(c) => {
                let Some(cls) = self.u.class_symbol(c) else { return true };
                let owner_is_trait =
                    self.u.symbol(sym).owner.is_some_and(|o| self.u.symbol(o).flags.has(TRAIT));
                let java_field = self.u.targets_jvm() && self.is_java_member(sym);
                self.u.is_static_owner(cls)
                    || self.is_param_or_accessor(sym)
                        && !java_field
                        && !self.u.symbol(cls).flags.has(TRAIT)
                        && !owner_is_trait
                        && self.enclosing_class(ctx.owner) == Some(cls)
            }
            Type::Sym(_, s) => self.u.symbol(s).flags.has(tasty::tags::OBJECT) && self.is_static_term(s),
            Type::TermRef(q, name) => {
                let s = self.u.resolve(q, name, false);
                s.is_some_and(|s| self.u.symbol(s).flags.has(tasty::tags::OBJECT) && self.is_static_term(s))
            }
            _ => true,
        }
    }

    /// Replaces `prefix`, a path to the static object owning static class `class`, by the `this`
    /// of that object: the class reference a constructor proxy creates, which a static owner does
    /// not see from the path (dotty's `underlyingClassRef` of `applyProxyResultType`).
    pub fn static_class_prefix(&mut self, prefix: Option<TypeId>, class: SymbolId) -> Option<TypeId> {
        let owner = self.u.symbol(class).owner?;
        let path = prefix.and_then(|p| self.u.sym_of(p)).is_some_and(|m| self.u.symbol(m).kind.is_term());
        if !path || !self.u.is_static_module(owner) || !self.is_same_from_every_path(class) {
            return prefix;
        }
        let cls = self.u.intern_type(Type::Sym(None, owner));
        Some(self.u.intern_type(Type::This(cls)))
    }

    /// Tells whether class `class` is the same seen from every path to its owner: a package or a
    /// static object without opaque types (the opposite of dotty's `membersNeedAsSeenFrom`).
    pub fn is_same_from_every_path(&self, class: SymbolId) -> bool {
        let owner = self.u.symbol(class).owner;
        owner.is_some_and(|o| self.u.is_static_owner(o)) && !self.u.sees_opaques(class)
    }

    /// Whether module value `s` is reachable from the root through objects.
    pub fn is_static_term(&self, s: SymbolId) -> bool {
        self.u.is_static_symbol(s)
    }

    /// `this` or `C.this` as written (dotty's `typedThis`): the innermost enclosing class, or
    /// the one named `C`.
    pub fn typed_this(&mut self, id: NodeId, qual: Option<NodeId>, ctx: Ctx) -> TNodeId {
        let name = match qual.map(|q| self.ast.tree(q).clone()) {
            Some(syntax::ast::Tree::Ident { name }) => Some(name),
            Some(_) => return self.unsupported(id, "this qualifier"),
            None => None,
        };
        let mut cls = self.this_class(ctx.owner);
        if let Some(n) = name {
            let text = self.text(n.name).to_owned();
            let named = |u: &tasty::Universe, c: SymbolId| {
                let s = u.symbol(c);
                s.name == text
                    || s.flags.has(tasty::tags::OBJECT) && tasty::module_name(&s.name) == Some(text.as_str())
            };
            while let Some(c) = cls.filter(|&c| !named(self.u, c)) {
                cls = self.u.symbol(c).owner.and_then(|o| self.enclosing_class(o));
            }
        }
        let Some(cls) = cls else { return self.unsupported(id, "this outside a class") };
        if self.in_this_call_args(cls, ctx) {
            return self.unsupported(id, "this in the arguments of a self-constructor call");
        }
        let span = self.ast.span(id);
        let qual = match (qual, name) {
            (Some(q), Some(n)) => {
                let qspan = self.ast.span(q);
                self.tpd.node(T::Ident { name: n }, qspan, None, None)
            }
            _ => {
                let empty = TName { name: self.name(""), is_type: true };
                self.tpd.node(T::Ident { name: empty }, Span::NONE, None, None)
            }
        };
        let class = crate::defn::type_ref(self.u, cls);
        let tpe = self.u.intern_type(Type::This(class));
        self.tpd.node(T::This { qual }, span, Some(tpe), Some(cls))
    }

    /// `C.this` at `span` for a reference to module `sym` from inside its class `C`.
    pub fn module_this(&mut self, sym: SymbolId, span: Span, ctx: Ctx) -> Option<TNodeId> {
        if !self.u.symbol(sym).flags.has(tasty::tags::OBJECT) {
            return None;
        }
        let module_class = self.u.module_class(sym)?;
        let mut o = Some(ctx.owner);
        while let Some(s) = o.filter(|&s| s != module_class) {
            o = self.u.symbol(s).owner;
        }
        o?;
        let class = crate::defn::type_ref(self.u, module_class);
        let this = self.build().this(class, span);
        self.tpd.get_mut(this).span = span;
        Some(this)
    }
}
