// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NamerOps.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Constructor proxies: `C(args)` typed as `new C(args)` when `C` names a class but no value with
//! an `apply` member (dotty's `addConstructorProxies`, `newExpr`).

use super::paths::MAX_PATH_DEPTH;
use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::tags::{ABSTRACT, CASE, INVISIBLE, OBJECT, PROTECTED, SYNTHETIC, TRAIT};
use tasty::{Flags, Kind, Symbol, SymbolId, Type, TypeId, Universe};

/// Whether class `c` gets constructor proxies (dotty's `needsConstructorProxies`).
pub fn needs_constructor_proxies(u: &Universe, c: SymbolId) -> bool {
    let s = u.symbol(c);
    s.kind == Kind::Class
        && ![ABSTRACT, TRAIT, CASE, SYNTHETIC, OBJECT, INVISIBLE].iter().any(|&f| s.flags.has(f))
        && !s.name.starts_with(nme::ANON_CLASS)
}

/// The constructor proxy object of class `c`, outside its owner's declarations, protected if `c`
/// is, if it gets one (dotty's `classConstructorCompanion`).
pub fn proxy_module(u: &mut Universe, c: SymbolId) -> Option<SymbolId> {
    if !needs_constructor_proxies(u, c) {
        return None;
    }
    Some(u.constructor_proxy(c, |u| {
        let (name, owner) = (u.symbol(c).name.clone(), u.symbol(c).owner);
        let protected = u.symbol(c).flags.has(PROTECTED);
        let mut define = |name: String, kind| {
            let flags = Flags::default().with(OBJECT).with(SYNTHETIC);
            let flags = if protected { flags.with(PROTECTED) } else { flags };
            let (target, decls, tree, is_extern) = (None, Vec::new(), None, false);
            let name_kind = tasty::NameKind::Simple;
            let s = u.define(Symbol { name, kind, owner, flags, target, is_extern, name_kind, decls, tree });
            u.unenter(s);
            s
        };
        let class = define(tasty::module_class_name(&name), Kind::Class);
        let module = define(name, Kind::Val);
        let info = u.intern_type(Type::Sym(None, class));
        u.set_info(module, info);
        module
    }))
}

impl Typer<'_> {
    pub fn needs_constructor_proxies(&self, c: SymbolId) -> bool {
        needs_constructor_proxies(self.u, c)
    }

    /// `new C` for the constructor proxy `C` that identifier `id` named `name` refers to.
    pub fn proxy_ident(&mut self, id: NodeId, name: TName, pt: Pt, ctx: Ctx) -> TNodeId {
        let text = self.text(name.name).to_owned();
        let found = match self.find_ref(&text, true, ctx) {
            Ok(Some(found)) => found.syms.first().map(|&c| (found.prefix, c)),
            Ok(None) => return self.not_found_called(id, name, matches!(pt, Pt::Fun(_)), ctx),
            Err(_) => None,
        };
        let found = found.and_then(|(prefix, s)| match self.u.symbol(s).kind == Kind::Type {
            true if !self.is_exported_class(s) => {
                self.package_class_alias(s).map(|c| (None, c)).or_else(|| self.proxy_class(&text, ctx))
            }
            _ if !self.needs_constructor_proxies(s) && !self.is_exported_class(s) => {
                self.proxy_class(&text, ctx)
            }
            _ => Some((prefix, s)),
        });
        let found = found.filter(|&(_, c)| self.needs_constructor_proxies(c) || self.is_exported_class(c));
        let Some((prefix, class)) = found else { return self.no_proxy(id, name, ctx) };
        if let Err(what) = self.check_reference(class, prefix, ctx) {
            return self.unsupported(id, what);
        }
        let name = TName { is_type: true, ..name };
        let prefix = self.static_class_prefix(prefix, class);
        let tpe = self.ref_type(prefix, class);
        let span = self.ast.span(id);
        let tpt = if self.term_prefix_is_elidable(prefix, class, ctx) {
            self.tpd.node(T::Ident { name }, span, Some(tpe), Some(class))
        } else {
            self.this_select(span, name, tpe, class, ctx)
        };
        self.proxy_new(tpt, pt, ctx)
    }

    /// `new q.C` for the constructor proxy `q.C` that selection `id`, `name` of `qual` of type
    /// `qual_tpe`, refers to, if `C` is a class member of `qual_tpe` that gets proxies and no
    /// base class of its owner declares a term `C` (dotty's `memberExists`).
    pub fn proxy_select(
        &mut self,
        id: NodeId,
        (qual, qual_tpe): (TNodeId, tasty::TypeId),
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let text = self.text(name.name).to_owned();
        let members = self.type_members(qual_tpe, &text);
        let exported = members.iter().any(|&s| self.is_exported_type(s));
        if exported && !members.iter().any(|&s| self.is_exported_class(s)) {
            return Some(self.unsupported(id, super::imported_proxies::EXPORTED_PROXY));
        }
        let class = |t: &mut Self, c| t.u.symbol(c).kind == Kind::Class || t.is_exported_class(c);
        let classes: Vec<SymbolId> = members.into_iter().filter(|&c| class(self, c)).collect();
        let [class] = classes[..] else { return None };
        let owner = self.u.symbol(class).owner?;
        let term_exists = self.u.linearization(owner).into_iter().any(|b| {
            let decls = self.u.decls_named(b, &text);
            decls.iter().any(|&d| self.u.symbol(d).kind.is_term())
        });
        if term_exists || !exported && !self.needs_constructor_proxies(class) {
            return None;
        }
        if !self.is_accessible_from(class, Some(qual_tpe), ctx) {
            let message = self.cannot_be_accessed_message(class, qual_tpe, ctx);
            return Some(self.error(id, message));
        }
        if let Err(what) = self.check_reference(class, Some(qual_tpe), ctx) {
            return Some(self.unsupported(id, what));
        }
        let span = self.ast.span(id);
        let tpe = if self.u.is_same_from_every_path(class) {
            crate::defn::type_ref(self.u, class)
        } else {
            self.ref_type(Some(qual_tpe), class)
        };
        let name = TName { is_type: true, ..name };
        let tpt = self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), Some(class));
        Some(self.proxy_new(tpt, pt, ctx))
    }

    /// The class of a package without a companion object that type alias `s`, a class member,
    /// stands for, such as `java.lang.Exception` for `scala.Exception`.
    fn package_class_alias(&mut self, s: SymbolId) -> Option<SymbolId> {
        let alias_owner = self.u.symbol(s).owner?;
        if self.u.symbol(alias_owner).kind != Kind::Class {
            return None;
        }
        let tpe = self.u.intern_type(Type::Sym(None, s));
        let dealiased = self.u.dealias(tpe);
        if !matches!(self.u.ty(dealiased), Type::Sym(..) | Type::TypeRef(..)) {
            return None;
        }
        let c = self.u.class_symbol(dealiased)?;
        let owner = self.u.symbol(c).owner?;
        if self.u.symbol(c).kind != Kind::Class || self.u.symbol(owner).kind != Kind::Package {
            return None;
        }
        let name = self.u.symbol(c).name.clone();
        let decls = self.u.decls_named(owner, &name);
        let companion = decls.iter().any(|&d| self.u.symbol(d).flags.has(OBJECT));
        (!companion).then_some(c)
    }

    /// `new C` for `f`, a reference to the companion object of class `C` without an `apply`
    /// member, `None` if `C` gets no constructor proxies or `ctx` may not use them.
    pub fn proxy_companion(&mut self, f: TNodeId, pt: Pt, ctx: Ctx) -> Option<TNodeId> {
        let tpe = self.tpd.tpe(f);
        let widened = self.u.widen(tpe);
        let module_class = self.u.class_symbol(widened).filter(|&m| self.u.symbol(m).flags.has(OBJECT))?;
        let class = self.u.companion_class(module_class)?;
        if !self.needs_constructor_proxies(class)
            || !self.companion_proxies_accessible(class, module_class, ctx)
        {
            return None;
        }
        let module = self.tpd.sym(f)?;
        let is_module = self.u.module_class(module) == Some(module_class);
        let tpe = match *self.u.ty(tpe) {
            _ if self.u.is_same_from_every_path(class) => crate::defn::type_ref(self.u, class),
            Type::Sym(prefix, _) if is_module => self.ref_type(prefix, class),
            Type::This(_) => crate::defn::type_ref(self.u, class),
            _ if self.u.is_static_owner(module_class) => {
                let prefix = self.object_prefix(tpe, module_class);
                self.ref_type(prefix, class)
            }
            _ => return None,
        };
        let span = self.tpd.span(f);
        let tree = match *self.tpd.tree(f) {
            T::Ident { name } => T::Ident { name: TName { is_type: true, ..name } },
            T::Select { qualifier, name } => T::Select { qualifier, name: TName { is_type: true, ..name } },
            T::This { .. } => {
                let name = self.name(&self.u.symbol(class).name.clone());
                T::Ident { name: TName { name, is_type: true } }
            }
            _ => return None,
        };
        let tpt = self.tpd.node(tree, span, Some(tpe), Some(class));
        Some(self.proxy_new(tpt, pt, ctx))
    }

    /// Finds the prefix object class `object` is selected from in what `tpe` widens to, `Ids` for
    /// `Exp.C` of `object Exp { export Ids.C }`; `None` without one.
    fn object_prefix(&mut self, mut tpe: TypeId, object: SymbolId) -> Option<TypeId> {
        for _ in 0..MAX_PATH_DEPTH {
            if let Some((prefix, s)) = self.u.sym_ref(tpe)
                && (s == object || self.u.module_class(s) == Some(object))
            {
                return prefix;
            }
            tpe = self.u.by_name(tpe).or_else(|| self.u.widen_once(tpe))?;
        }
        None
    }

    /// `new tpt` selecting its constructor (dotty's `newExpr`).
    fn proxy_new(&mut self, tpt: TNodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        let span = self.tpd.span(tpt);
        let splice = self.ast.node(Tree::TypeTree);
        self.ast.with_span(splice, span);
        self.splices.insert(splice, tpt);
        let synthetic = Span::synthetic(span.start(), span.end());
        let new = self.ast.node(Tree::New { tpt: splice });
        self.ast.with_span(new, synthetic);
        let init = TName { name: self.name(nme::CONSTRUCTOR), is_type: false };
        let select = self.ast.node(Tree::Select { qualifier: new, name: init });
        self.ast.with_span(select, synthetic);
        self.typed_select(select, new, init, pt, ctx)
    }
}
