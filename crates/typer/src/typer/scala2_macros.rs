// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! Scala 2 macros: definitions, `def f: T = macro ???` (dotty's `typedScala2MacroBody` and
//! PostTyper's check for a Scala 3 implementation), and calls (dotty's `adaptNoArgs`).

use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::defn::type_ref;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::constant::Constant;
use syntax::ast::{NodeId, Tree};
use tasty::tags::{INLINE, MACRO};
use tasty::{SymbolId, Type, TypeId};

/// The error on the call of a Scala 2 macro.
const CALL_ERROR: &str = "Scala 2 macro cannot be used in Dotty. See https://docs.scala-lang.org/scala3/reference/dropped-features/macros.html
To turn this error into a warning, pass -Xignore-scala2-macros to the compiler";

/// The warning on the call of a Scala 2 macro under `-Xignore-scala2-macros`.
const CALL_WARNING: &str = "Scala 2 macro cannot be used in Dotty, this call will crash at runtime. See https://docs.scala-lang.org/scala3/reference/dropped-features/macros.html";

/// The refusal of an implicit search that meets a Scala 2 macro under `-Xignore-scala2-macros`.
const IGNORED_CANDIDATE: Refusal = Refusal::gap("implicit Scala 2 macro under -Xignore-scala2-macros");

/// The Scala 2 macros the library may define without a Scala 3 implementation.
const WITHOUT_IMPLEMENTATION: [&str; 3] =
    ["scala.StringContext.s", "scala.StringContext.raw", "scala.StringContext.f"];

impl Typer<'_> {
    /// Tells whether `sym` is a Scala 2 macro, of a Scala 2 library or defined in Scala 3 (dotty's
    /// `isScala2Macro`).
    pub fn is_scala2_macro(&self, sym: SymbolId) -> bool {
        let flags = self.u.symbol(sym).flags;
        flags.has(MACRO) && !flags.has(INLINE)
    }

    /// Checks implicit candidate `sym` before a search refers to it: a Scala 2 macro fails with
    /// `misfit`, as its call is an error, and the search goes on with the next candidate; refuses
    /// the search under `-Xignore-scala2-macros`, where dotty accepts the macro.
    pub fn check_scala2_macro_candidate(&self, sym: SymbolId, misfit: Refusal) -> Result<(), Refusal> {
        match self.is_scala2_macro(sym) {
            false => Ok(()),
            true if self.ignore_scala2_macros => Err(IGNORED_CANDIDATE),
            true => Err(misfit),
        }
    }

    /// Reports `tree` if it calls a Scala 2 macro other than the string interpolators and returns
    /// it; under `-Xignore-scala2-macros` warns and returns `throw new MatchError(..)` ascribed the
    /// type of `tree`. `None` for any other tree.
    pub fn scala2_macro_call(&mut self, tree: TNodeId) -> Option<TNodeId> {
        let sym = self.tpd.sym(self.tpd.meth_part(tree)).filter(|&s| self.is_scala2_macro(s))?;
        if WITHOUT_IMPLEMENTATION.contains(&self.u.full_name(sym).as_str()) {
            return None;
        }

        let at = self.tpd.span(tree).start_pos();
        if !self.ignore_scala2_macros {
            self.error_at(at, CALL_ERROR);
            return Some(tree);
        }
        self.warning_at(at, CALL_WARNING);
        Some(self.unexpanded_macro_error(tree, sym).unwrap_or_else(|what| {
            self.unsupported_at(at, what);
            tree
        }))
    }

    /// Builds `throw new MatchError(..): T`, which stands for call `tree` of type `T` of Scala 2
    /// macro `sym`.
    fn unexpanded_macro_error(&mut self, tree: TNodeId, sym: SymbolId) -> Result<TNodeId, Refusal> {
        const MISSING: Refusal = Refusal::gap("scala.MatchError missing in the library");
        let (span, tpe) = (self.tpd.span(tree), self.widen_if_unstable(self.tpd.tpe(tree)));
        let name = self.full_name_string(sym);
        let text =
            format!("Reached unexpanded Scala 2 macro call to {name} compiled with -Xignore-scala2-macros.");
        let class = self.resolve_full_name("scala.MatchError", true).ok_or(MISSING)?;
        let ctor = self.u.decl(class, nme::CONSTRUCTOR).ok().and_then(|d| d.first().copied());
        let raw = type_ref(self.u, class);
        let tpt = self.tpd.node(T::TypeTree { inferred: false }, span, Some(raw), None);
        let new = self.tpd.node(T::New { tpt }, span, Some(raw), None);
        let select = self.build().select(new, ctor.ok_or(MISSING)?, span);
        let text = self.build().literal(Constant::String(text.encode_utf16().collect()), span);
        let error = self.build().apply(select, &[text], raw, span);

        let throw = self.throw_method();
        let throw_tpe = self.u.intern_type(Type::Sym(None, throw));
        let fun = self.build().ident(throw, throw_tpe, span);
        let nothing = type_ref(self.u, self.u.defn().nothing);
        let expr = self.build().apply(fun, &[error], nothing, span);
        let tpt = self.tpd.node(T::TypeTree { inferred: true }, span, Some(tpe), None);
        Ok(self.tpd.node(T::Typed { expr, tpt }, span, Some(tpe), None))
    }

    /// Right-hand side `rhs` of method `sym` defined by `def` typed against its result type
    /// `result`, a Scala 2 macro's against `Any`.
    pub fn typed_def_rhs(
        &mut self,
        (def, sym): (NodeId, SymbolId),
        rhs: NodeId,
        result: TypeId,
        ctx: Ctx,
    ) -> TNodeId {
        if !self.is_scala2_macro(sym) {
            return self.in_method_body(ctx, false, |t| t.typed(rhs, Pt::Type(result), ctx));
        }
        let intrinsic = matches!(*self.ast.tree(rhs), Tree::Ident { name } if self.text(name.name) == "???");
        if !intrinsic {
            return self.unsupported(rhs, "Scala 2 macro implementation");
        }
        if !self.has_scala3_implementation(sym) {
            let span = self.ast.span(def);
            self.error_at(span, "No Scala 3 implementation found for this Scala 2 macro.");
        }
        self.typed(rhs, Pt::Any, ctx)
    }

    /// Whether Scala 2 macro `sym` is one of the library's or its owner declares a method of its
    /// name and signature that is not a Scala 2 macro.
    fn has_scala3_implementation(&mut self, sym: SymbolId) -> bool {
        let Some(owner) = self.u.symbol(sym).owner else { return false };
        if WITHOUT_IMPLEMENTATION.contains(&self.u.full_name(sym).as_str())
            || self.u.full_name(owner) == crate::defn::REFLECT_PACKAGE_CLASS
        {
            return true;
        }
        if !self.u.is_class(owner) {
            return false;
        }
        let name = self.u.symbol(sym).name.clone();
        let site = self.u.this_type(owner);
        let signature = self.u.signature(site, sym, false);
        let siblings = self.u.decls_named(owner, &name);
        siblings.iter().for_each(|&p| self.complete(p));
        siblings
            .into_iter()
            .any(|p| p != sym && !self.is_scala2_macro(p) && self.u.signature(site, p, false) == signature)
    }
}
