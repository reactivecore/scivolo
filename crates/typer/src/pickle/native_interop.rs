// Derived from Scala Native 0.5.12 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/PrepNativeInterop.scala
//! The annotations nscplugin's `PrepNativeInterop` gives definitions before pickling.

use super::{Refusal, TreePickler};
use crate::defn::type_ref;
use names::nme;
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::{ANNOTATION, APPLY, EXTENSION, NEW, SELECTin};

/// The package and name of Scala Native's `@nonExtern`.
const NON_EXTERN_PACKAGE: &str = "scala.scalanative.annotation";
const NON_EXTERN: &str = "nonExtern";

/// The full name of the class of Scala Native's `@extern`.
const EXTERN: &str = "scala.scalanative.unsafe.package$.extern";

impl TreePickler<'_> {
    /// Writes `@nonExtern` for definition `sym` at `span` if it is an extension method or an
    /// implicit class's conversion method of an extern object or trait, as `PrepNativeInterop`'s
    /// `transformDefDef` adds it (`Annotation(cls, sym.span)`).
    pub fn native_annotations(&mut self, sym: SymbolId, span: Span) -> Result<(), Refusal> {
        let Some(class) = self.non_extern_class().filter(|_| self.is_non_extern(sym)) else {
            return Ok(());
        };
        let init = self.u.decls_named(class, nme::CONSTRUCTOR).first().copied();
        let init = init.ok_or("an annotation class without a constructor")?;
        let class = type_ref(self.u, class);
        self.with_length(ANNOTATION, &mut |p| {
            p.ty(class, false)?;
            p.with_length(APPLY, &mut |p| {
                p.with_length(SELECTin, &mut |p| {
                    p.signed_name(init, true)?;
                    p.byte(NEW);
                    p.synthetic_here(Span::at(span.point()), None);
                    p.ty(class, false)?;
                    p.ty(class, false)
                })
            })
        })
    }

    /// Whether `PrepNativeInterop` makes `sym` not extern.
    fn is_non_extern(&mut self, sym: SymbolId) -> bool {
        let Some(owner) = self.u.symbol(sym).owner else { return false };
        let extern_type = (self.u.is_module_class(owner) || self.u.is_trait(owner))
            && (self.u.symbol(owner).is_extern || self.u.is_annotated(owner, EXTERN));
        let candidate = self.u.symbol(sym).flags.has(EXTENSION) || self.wrapped_constructor(sym).is_some();
        let full = format!("{NON_EXTERN_PACKAGE}.{NON_EXTERN}");
        extern_type && candidate && !self.u.is_annotated(sym, &full)
    }

    fn non_extern_class(&mut self) -> Option<SymbolId> {
        let package = self.u.package(NON_EXTERN_PACKAGE)?;
        let decls = self.u.decl(package, NON_EXTERN).ok()?;
        decls.into_iter().find(|&d| self.u.is_class(d))
    }
}
