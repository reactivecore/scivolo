// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Constructor proxies outside calls: `C.apply` as a function value or with type arguments, and
//! the constructor the body of `C(_)` calls.

use super::errors::{message, not_a_member};
use super::select::SelectedMember;
use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use syntax::diag::ErrorMessageId::PhantomSymbolNotValue;
use syntax::diag::Message;
use tasty::tags::OBJECT;
use tasty::{SymbolId, Type, TypeId};

/// Words dotty's `ConstructorProxyNotValue` for the proxy described as `symbol`.
fn phantom_symbol_not_value(symbol: &str) -> Message {
    let text = format!("constructor proxy {symbol} cannot be used as a value");
    message(PhantomSymbolNotValue, "Type", true, text)
}

/// Describes a constructor that `C.apply` of a constructor proxy refers to.
pub struct ProxyApply {
    /// Whether it may be a function value.
    function: bool,
    /// The span of `C.apply`, which the function value gets.
    pub span: Span,
}

impl Typer<'_> {
    /// Determines what the constructor proxy that qualifier `id` may name is used for: `pt`
    /// itself if it is a call's, the prototype of `id.apply` if that is selected, as `C` of
    /// `C.apply` or `C.apply[Int](1)`; `None` for a use as a value.
    pub fn proxy_use(&self, id: NodeId, pt: Pt) -> Option<Pt> {
        if matches!(pt, Pt::Fun(_) | Pt::PolyFun(_)) {
            return Some(pt);
        }
        let (name, selected) = self.selected_members.get(&id)?.member;
        (self.text(name) == nme::APPLY).then_some(selected)
    }

    /// Types identifier `id` named `name` as `new C` if it is the constructor proxy `C` of a
    /// selected `C.apply`.
    pub fn proxy_as_apply(&mut self, id: NodeId, name: TName, ctx: Ctx) -> Option<TNodeId> {
        let selected = self.proxy_use(id, Pt::Any)?;
        let text = self.text(name.name).to_owned();
        self.proxied_class(&text, ctx)?;
        let new = self.proxy_ident(id, name, selected, ctx);
        Some(self.marked_proxy_apply(new))
    }

    /// Types selection `id`, `name` of `qual` of type `qual_tpe`, as `new q.C` if it is the
    /// constructor proxy `q.C` called or selected `apply` of, or `C.apply` of an object `C`
    /// without an `apply`.
    pub fn selected_proxy(
        &mut self,
        id: NodeId,
        (qual, qual_tpe): (TNodeId, TypeId),
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        if self.text(name.name) == nme::APPLY
            && let Some(new) = self.proxy_companion(qual, pt, ctx)
        {
            return Some(self.marked_proxy_apply(new));
        }
        let selected = self.proxy_use(id, pt)?;
        let new = self.proxy_select(id, (qual, qual_tpe), name, selected, ctx)?;
        match matches!(pt, Pt::Fun(_) | Pt::PolyFun(_)) {
            true => Some(new),
            false => Some(self.marked_proxy_apply(new)),
        }
    }

    /// Marks `new`, a constructor `new C`, as what `C.apply` of a constructor proxy refers to. One
    /// constructor without type parameters stays a method that `adapt` may turn into a function
    /// value; others need their arguments, as dotty converts them to `new` expressions first
    /// (`newExpr` in `adapt1`).
    pub fn marked_proxy_apply(&mut self, new: TNodeId) -> TNodeId {
        let single = self.tpd.sym(new).is_some_and(|init| {
            let class = self.u.symbol(init).owner;
            class.is_some_and(|c| {
                self.u.type_params(c).is_empty() && self.u.decls_named(c, nme::CONSTRUCTOR).len() == 1
            })
        });
        let span = self.tpd.span(new);
        self.proxy_applies.insert(new, ProxyApply { function: single, span });
        new
    }

    /// Tells whether `tree` is `C.apply` of a constructor proxy, typed as `new C`.
    pub fn is_proxy_apply(&self, tree: TNodeId) -> bool {
        self.proxy_applies.contains_key(&tree)
    }

    /// Tells whether `tree` is `C.apply` of a constructor proxy that may be a function value.
    pub fn is_proxy_method(&self, tree: TNodeId) -> bool {
        self.proxy_applies.get(&tree).is_some_and(|p| p.function)
    }

    /// Reports constructor proxy `id` named `text` used as a value, as `val f = C` (dotty's
    /// `ConstructorProxyNotValue`), or for a member it lacks, as `C.missing` (`NotAMember`), if
    /// `text` names a class with proxies.
    pub fn proxy_not_value(&mut self, id: NodeId, text: &str, ctx: Ctx) -> Option<TNodeId> {
        let (_, class) = self.proxied_class(text, ctx)?;
        if self.is_exported_class(class) {
            return None;
        }
        let shown = format!("object {text}");
        if let Some(&SelectedMember { member: (name, _), select }) = self.selected_members.get(&id) {
            let name = self.text(name).to_owned();
            if self.class_members(self.defn.object, &name).is_empty() {
                return Some(self.error(select, not_a_member(&name, false, &shown, "")));
            }
        }
        Some(self.error(id, phantom_symbol_not_value(&shown)))
    }

    /// Reports `tree`, a `C.apply` of a constructor proxy whose first clause is implicit, used as
    /// a value (dotty's `ConstructorProxyNotValue`).
    pub fn proxy_apply_not_value(&mut self, tree: TNodeId) -> TNodeId {
        let span = self.tpd.span(tree);
        self.error_at(span, phantom_symbol_not_value("method apply"));
        self.error_tree(span)
    }

    /// Finds the constructor that function `fun` of a call calls through a constructor proxy: `C`,
    /// `p.C`, or either with `.apply`, where `C` names a class with one constructor and no value
    /// with an `apply`. Its info is as a member of the class, leading implicit clauses left out;
    /// polymorphic for a generic class. The qualifier `p` is typed in `ctx` and spliced.
    pub fn proxy_callee(&mut self, fun: NodeId, ctx: Ctx) -> Option<(TypeId, Option<SymbolId>)> {
        let (prefix, class) = match *self.ast.tree(fun) {
            Tree::Ident { name } if !name.is_type => self.proxy_callee_named(name, ctx)?,
            Tree::Select { qualifier, name } if self.text(name.name) == nme::APPLY && !name.is_type => {
                return self.proxy_callee(qualifier, ctx);
            }
            Tree::Select { qualifier, name } if !name.is_type && self.is_path_tree(qualifier) => {
                let text = self.text(name.name).to_owned();
                let tpe = self.callee_qualifier(fun, qualifier, name, ctx);
                (Some(tpe), self.proxied_member(tpe, &text)?)
            }
            _ => return None,
        };
        self.complete(class);
        let [init] = self.class_members(class, nme::CONSTRUCTOR)[..] else { return None };
        self.complete(init);

        let site = match prefix {
            Some(prefix) => self.ref_type(Some(prefix), class),
            None => crate::defn::type_ref(self.u, class),
        };
        let mut info = self.u.member_info(site, init);
        while let Some(m) = self.u.method(info).filter(|m| m.implicit) {
            info = m.result;
        }
        Some((info, Some(init)))
    }

    /// Finds the class `name` stands for as a function: one with a constructor proxy, or the class
    /// of an object without an `apply`; with its prefix.
    fn proxy_callee_named(&mut self, name: TName, ctx: Ctx) -> Option<(Option<TypeId>, SymbolId)> {
        let text = self.text(name.name).to_owned();
        let Ok(Some(found)) = self.find_ref(&text, false, super::imported_proxies::applying(ctx)) else {
            return self.proxied_class(&text, ctx).filter(|&(_, c)| self.needs_constructor_proxies(c));
        };
        let [object] = found.syms[..] else { return None };
        let class = self.companion_proxied(object)?;
        Some((found.prefix, class))
    }

    /// Finds the class with constructor proxies that term `text` of a value of type `tpe` calls:
    /// a member class without a term of its name, or that of an object without an `apply`.
    fn proxied_member(&mut self, tpe: TypeId, text: &str) -> Option<SymbolId> {
        let members = self.type_members(tpe, text);
        let terms: Vec<SymbolId> = members.iter().copied().filter(|&s| !self.u.is_type_symbol(s)).collect();
        match terms[..] {
            [] => members.into_iter().find(|&c| self.needs_constructor_proxies(c)),
            [object] => self.companion_proxied(object),
            _ => None,
        }
    }

    /// Finds the class with constructor proxies whose companion is `object`, an object without an
    /// `apply` member.
    fn companion_proxied(&mut self, object: SymbolId) -> Option<SymbolId> {
        if !self.u.symbol(object).flags.has(OBJECT) {
            return None;
        }
        let module_class = self.u.module_class(object)?;
        let tpe = self.u.intern_type(Type::Sym(None, module_class));
        if !self.type_members(tpe, nme::APPLY).is_empty() {
            return None;
        }
        self.u.companion_class(module_class).filter(|&c| self.needs_constructor_proxies(c))
    }
}
