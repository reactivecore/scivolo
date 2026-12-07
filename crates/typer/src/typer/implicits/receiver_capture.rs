// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Wildcard capture of a selection's receiver before an extension method or a conversion.

use super::super::{Pt, Typer};
use super::{Goal, Viewed};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{SymbolId, Type};

impl Typer<'_> {
    /// Receiver `qual` of a call of one of extension methods `methods` of an implicit scope, cast
    /// to its type with wildcards captured unless one of them takes it by name (dotty's
    /// `captureWildcardsCompat` in `adapt` to the selection, its view search finding the
    /// extension, then `checkNoWildcardCaptureForCBN`); an extension method in scope is no view.
    pub fn captured_receiver(&mut self, qual: TNodeId, methods: &[SymbolId]) -> TNodeId {
        if methods.iter().any(|&m| by_name_receiver(self, m)) {
            return qual;
        }
        let t = self.zonk(self.tpd.tpe(qual));
        match self.captured_wildcards(t) {
            Some(captured) => self.cast_to_captured(qual, captured).unwrap_or(qual),
            None => qual,
        }
    }

    /// Receiver `qual` of a selection of `name` that its type has no member for, cast to its type
    /// with wildcards captured if a given or implicit-scope view finds `name` for that type, as
    /// the companion's `extension [T](s: Setting[T]) def value(using Ctx)` or a
    /// `Conversion[Setting[T], Rich[T]]` for `s: Setting[?]` (dotty's `captureWildcardsCompat`
    /// in `adaptToSubType` before `tryExtensionOrConversion`); else `qual`, also if the found
    /// conversion takes it by name (`checkNoWildcardCaptureForCBN` failing the view).
    pub fn captured_selection(&mut self, qual: TNodeId, name: &str, pt: Pt, ctx: Ctx) -> TNodeId {
        let t = self.zonk(self.tpd.tpe(qual));
        let Some(captured) = self.captured_wildcards(t) else { return qual };
        let Ok(cast) = self.cast_to_captured(qual, captured) else { return qual };
        let diags = self.diags.items.len();
        let (found, clean, _) = self.speculatively(|t| t.viewed(cast, Goal::of_select(name, pt), ctx));
        self.diags.items.truncate(diags);
        match found {
            Ok(Some(Viewed::Converted(q))) if clean && by_name_conversion(self, q) => qual,
            Ok(Some(_)) if clean => cast,
            _ => qual,
        }
    }
}

/// Tells whether the conversion that `converted` applies takes its argument by name, as
/// `implicit def byName[T](t: => T): Must[T]`.
fn by_name_conversion(t: &mut Typer<'_>, mut converted: TNodeId) -> bool {
    while let T::Apply { fun, .. } | T::TypeApply { fun, .. } = *t.tpd.tree(converted) {
        converted = fun;
    }
    t.tpd.sym(converted).is_some_and(|m| by_name_receiver(t, m))
}

/// Tells whether extension method `m` takes its receiver, the first parameter after its leading
/// using clauses, by name.
fn by_name_receiver(t: &mut Typer<'_>, m: SymbolId) -> bool {
    t.complete(m);
    let mut info = t.u.info(m);
    loop {
        match *t.u.ty(info) {
            Type::Poly { result, .. } | Type::Method { result, implicit: true, .. } => info = result,
            Type::Method { params, .. } => {
                let Some(&(_, first)) = t.u.params_of(params).first() else { return false };
                return t.u.by_name(first).is_some();
            }
            _ => return false,
        }
    }
}
