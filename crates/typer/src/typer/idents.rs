// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Identifiers (dotty's `typedIdent`) and the references they make.

use super::imported_proxies::{CONSTRUCTOR_PROXY, EXPORTED_PROXY, applied_name};
use super::overloads::{AMBIGUOUS, NO_APPLICABLE, NO_EXPECTED, NO_SIZE, OVERLOADED_REFERENCE, Unchosen};
use super::refined_imports::REFINED_IMPORT;
use super::refined_self_names::REFINED_SELF;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, TName};
use tasty::{SymbolId, Type, TypeId};

/// What a name refers to: its prefix (`None` for a local) and the symbols it denotes, several
/// for an overloaded method.
#[derive(Clone)]
pub struct Found {
    pub prefix: Option<TypeId>,
    pub syms: Vec<SymbolId>,
    /// The import that supplies the symbols, by its index in the typer's imports.
    pub import: Option<usize>,
}

impl Typer<'_> {
    pub fn members_found(&mut self, prefix: TypeId, name: &str, is_type: bool) -> Option<Found> {
        let members = self.type_members(prefix, name);
        self.found_of(prefix, members, is_type)
    }

    /// `members_found` as selected in `ctx`: of an intersection's matching members, those
    /// inaccessible in `ctx` hidden.
    pub fn members_found_in(&mut self, prefix: TypeId, name: &str, is_type: bool, ctx: Ctx) -> Option<Found> {
        let members = self.type_members_in(prefix, name, ctx);
        self.found_of(prefix, members, is_type)
    }

    fn found_of(&self, prefix: TypeId, members: Vec<SymbolId>, is_type: bool) -> Option<Found> {
        let syms: Vec<SymbolId> =
            members.into_iter().filter(|&s| self.u.is_type_symbol(s) == is_type).collect();
        (!syms.is_empty()).then_some(Found { prefix: Some(prefix), syms, import: None })
    }

    pub fn typed_ident(&mut self, id: NodeId, name: TName, pt: Pt, ctx: Ctx) -> TNodeId {
        let text = self.text(name.name).to_owned();
        if ctx.mode.is(Mode::PATTERN) && text == nme::WILDCARD {
            return self.wildcard_pattern(id, name, pt);
        }
        if ctx.mode.is(Mode::PATTERN) && !name.is_type && self.is_var_pattern(id, &text) {
            return self.pattern_var(id, name, pt, ctx);
        }
        if self.quoted_type_var(id, ctx).is_some() {
            return self.typed_quoted_type_var(id, name, pt);
        }
        if (text == nme::ROOT_PKG || text == nme::EMPTY_PACKAGE) && !name.is_type {
            let root = self.u.root();
            let tpe = self.u.intern_type(Type::Package(root));
            let ident = self.tpd.node(T::Ident { name }, self.ast.span(id), Some(tpe), Some(root));
            if text == nme::ROOT_PKG {
                let (no_prefix, name) = (self.u.intern_type(Type::NoPrefix), self.u.intern_name(&text));
                let path = self.u.intern_type(Type::TermRef(no_prefix, name));
                self.tpd.set_path_type(ident, path);
            }
            return ident;
        }
        let before = self.u.refused_lookups();
        let found = match self.preset_refs.remove(&id) {
            Some(found) => Ok(Some(found)),
            None => self.find_ref(&text, name.is_type, applied_name(pt, ctx)),
        };
        if let Some(refused) = self.lookup_refusal(id, before) {
            return refused;
        }
        let found = match found {
            Ok(Some(found)) if self.is_error_found(&found) => return self.error_tree(self.ast.span(id)),
            Ok(Some(found)) => found,
            Ok(None) if matches!(pt, Pt::Fun(_) | Pt::PolyFun(_)) && !name.is_type => {
                return self.proxy_ident(id, name, pt, ctx);
            }
            Ok(None) | Err(CONSTRUCTOR_PROXY | EXPORTED_PROXY)
                if !name.is_type
                    && let Some(proxied) = self.proxy_as_apply(id, name, ctx) =>
            {
                return proxied;
            }
            Ok(None) => {
                if let Some(t) = self.unresolved_term(id, name, ctx) {
                    return t;
                }
                return self.not_found(id, name, ctx);
            }
            Err(CONSTRUCTOR_PROXY) if matches!(pt, Pt::Fun(_) | Pt::PolyFun(_)) => {
                return self.proxy_ident(id, name, pt, ctx);
            }
            Err(CONSTRUCTOR_PROXY) if let Some(error) = self.proxy_not_value(id, &text, ctx) => return error,
            Err(REFINED_IMPORT) => return self.refined_import_ident(id, name, ctx),
            Err(REFINED_SELF) => return self.refined_self_ident(id, name, pt, ctx),
            Err(what) => return self.unsupported(id, what),
        };
        if let [s] = found.syms[..]
            && self.u.symbol(s).owner.is_some_and(|c| self.self_named(c, &text) == Some(s))
        {
            return self.self_ref(id, name, s);
        }
        if !name.is_type
            && let Some(sel) = self.local_extension_selection(id, name, &found.syms, pt, ctx)
        {
            return sel;
        }
        let sym = match self.choose_reference(id, (&found.syms, found.prefix), pt, ctx) {
            Ok(sym) => sym,
            Err(Unchosen { what: what @ (NO_APPLICABLE | NO_SIZE | AMBIGUOUS), ambiguous })
                if !self.unusable_for_inference(pt) =>
            {
                return match self.overload_error(id, (&found.syms, found.prefix), (pt, ctx), ambiguous) {
                    Some(error) => error,
                    None => self.unsupported(id, what),
                };
            }
            Err(Unchosen { what: what @ (OVERLOADED_REFERENCE | NO_EXPECTED), .. }) => {
                let alts = (&found.syms[..], found.prefix);
                return (self.unmatched_in_checked_code(id, alts, (pt, ctx)))
                    .unwrap_or_else(|| self.unchosen(id, what, pt));
            }
            Err(e) => return self.unchosen(id, e.what, pt),
        };
        if let Err(what) = self
            .check_reference(sym, found.prefix, ctx)
            .and_then(|()| self.check_erased_reference(sym, pt, ctx))
        {
            return self.unsupported(id, what);
        }
        if self.is_staging_method(sym) {
            return self.unsupported(id, super::source_splices::STAGING_REFERENCE);
        }
        if let Err(what) = self.check_value(sym, name, pt, ctx) {
            let Some(object) = self.package_object_value(sym, ctx) else {
                return self.refused_value(id, sym, what);
            };
            let qual = self.typed_ident(id, name, Pt::Any, ctx.with_mode(ctx.mode.with(Mode::QUALIFIER)));
            let span = self.ast.span(id);
            return self.build().select(qual, object, span);
        }
        if name.is_type && self.u.full_name(sym).starts_with("scala.Impure") {
            return self.unsupported(id, "impure function type");
        }
        if text == nme::DEFERRED && self.u.full_name(sym).starts_with("scala.compiletime.") {
            return self.unsupported(id, "deferred given");
        }
        let tpe = self.ref_type(found.prefix, sym);
        let span = self.ast.span(id);
        let overloaded_accessor = self.is_param_or_accessor(sym)
            && self.is_overloaded_value(sym, &found.syms)
            && found.prefix.is_some_and(|p| {
                let class = self.u.this_of(p).and_then(|c| self.u.class_symbol(c));
                class.is_some_and(|c| !self.u.is_static_owner(c))
            });
        if overloaded_accessor || !self.prefix_is_elidable(tpe, ctx) {
            let reference = match () {
                _ if name.is_type => self.type_tree(tpe, span, false),
                _ => match self.module_this(sym, span, ctx) {
                    Some(this) => this,
                    None => self.this_select(span, name, tpe, sym, ctx),
                },
            };
            if self.u.symbol(sym).name != text {
                self.tpd.set_original_name(reference, name);
            }
            return reference;
        }
        let ident = self.tpd.node(T::Ident { name }, span, Some(tpe), Some(sym));
        if let Some(path) = found.import.and_then(|i| self.imported_path_type(i, tpe)) {
            self.tpd.set_path_type(ident, path);
        }
        ident
    }

    pub fn is_named_package_object(&self, c: SymbolId) -> bool {
        crate::defn::is_named_package_object(self.u, c)
    }

    /// Makes a reference to member `m` from inside its class: an identifier if the class is a
    /// static owner, else a selection from its `this` (dotty's `ref`).
    pub fn member_ref(&mut self, m: SymbolId, span: syntax::ast::Span) -> TNodeId {
        let cls = self.u.symbol(m).owner.expect("a member");
        if self.u.is_static_owner(cls) {
            let prefix = crate::defn::owner_prefix(self.u, cls);
            let tpe = self.u.intern_type(Type::Sym(Some(prefix), m));
            return self.build().ident(m, tpe, span);
        }
        let class_type = crate::defn::type_ref(self.u, cls);
        let this = self.build().this(class_type, span);
        self.build().select(this, m, span)
    }
}
