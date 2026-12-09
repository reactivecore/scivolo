// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! dotty's `checkOverride` of the method of `Mirror.Product` or `Mirror.Sum` that a companion
//! object becoming its class's mirror after the typer implements by a method it has.

use super::super::Typer;
use super::OverrideChecks;
use super::override_kinds::report_override_error;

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
        let Some(d) = t.existing_mirror_method(self.cls, &mirror) else { return };
        let Some(&m) = t.u.decls_named(mirror.mirror, mirror.name).first() else { return };
        let info = t.u.member_info(self.site, d);
        let result = t.u.result_type(info);
        if !t.conforms(result, mirror.result) {
            report_override_error(t, self.site, (d, m), self.span, "has incompatible type");
        }
    }
}
