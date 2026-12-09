// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! dotty's `checkOverride` of the method of `Mirror.Product` or `Mirror.Sum` that a companion
//! object becoming its class's mirror after the typer implements by a method it has.

use super::super::Typer;
use super::OverrideChecks;
use super::override_kinds::report_override_error;
use crate::defn::MIRRORED_MONO_TYPE;
use names::nme;
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Notes an error (E164) when the class is a companion object that becomes its class's
    /// mirror and its own or an inherited `fromProduct(p: Product)` does not return its class, or
    /// `ordinal(x: K)` an `Int`, as `object C extends B[Product]` with
    /// `trait B[T] { def fromProduct(p: T): Any }`. Runs once the classes of the unit are typed:
    /// whether a sealed class is a generic sum depends on its children.
    pub fn mirror_override(&self, t: &mut Typer<'_>) {
        if !t.u.is_module_class(self.cls) {
            return;
        }
        let Some(mirror) = t.companion_mirror(self.cls) else { return };
        if mirror.name == nme::FROM_PRODUCT && has_mono_type(t, self.cls) {
            return;
        }
        let Some(d) = t.existing_mirror_method(self.cls, &mirror) else { return };
        let Some(&m) = t.u.decls_named(mirror.mirror, mirror.name).first() else { return };
        let info = t.u.member_info(self.site, d);
        let result = t.u.result_type(info);
        if !t.conforms(result, mirror.result) {
            report_override_error(t, self.site, (d, m), self.span, "has incompatible type");
        }
    }
}

/// Whether object class `module_class` has or inherits a concrete type `MirroredMonoType`, which
/// the mirror's `fromProduct` then returns instead of its class.
fn has_mono_type(t: &mut Typer<'_>, module_class: SymbolId) -> bool {
    let bases = t.u.linearization(module_class);
    let types: Vec<SymbolId> =
        bases.into_iter().flat_map(|b| t.u.decls_named(b, MIRRORED_MONO_TYPE)).collect();
    types.into_iter().any(|s| {
        t.complete(s);
        let info = t.u.info(s);
        t.u.symbol(s).kind == Kind::Type && t.u.type_alias(info).is_some()
    })
}
