// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/transform/ElimErasedValueType.scala
//! dotty's `checkOverride` and `checkNoClashes` of the method of `Mirror.Product` or `Mirror.Sum`
//! that a companion object inherits once it becomes its class's mirror after the typer.

use super::super::Typer;
use super::OverrideChecks;
use super::context_result_clashes::ComparedPairs;
use super::name_clashes::{ErasedMethod, at_run_time};
use super::override_kinds::{INCOMPATIBLE, report_override_error};
use crate::defn::MIRRORED_MONO_TYPE;
use crate::typer::implicits::CompanionMirror;
use names::{name_kinds, nme};
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Records the method a companion object that becomes its class's mirror has as the
    /// mirror's (`Tpd::mark_mirror_method`). Notes an error (E164) when its own or an inherited
    /// `fromProduct(p: Product)` does not return its class, or `ordinal(x: K)` an `Int`, as `object C extends B[Product]` with
    /// `trait B[T] { def fromProduct(p: T): Any }`; else one (E120) when the mirror's method
    /// clashes with one of its methods (`mirror_clash`). Runs once the classes of the unit are
    /// typed: whether a sealed class is a generic sum depends on its children.
    pub fn mirror_override(&self, t: &mut Typer<'_>) {
        if !t.u.is_module_class(self.cls) {
            return;
        }
        let Some(mirror) = t.companion_mirror(self.cls) else { return };
        let existing = t.existing_mirror_method(self.cls, &mirror);
        t.tpd.mark_mirror_method(self.cls, existing);
        if mirror.name == nme::FROM_PRODUCT && has_mono_type(t, self.cls) {
            return;
        }
        let Some(&m) = t.u.decls_named(mirror.mirror, mirror.name).first() else { return };
        if let Some(d) = existing {
            let info = t.u.member_info(self.site, d);
            let result = t.u.result_type(info);
            if !t.conforms(result, mirror.result) {
                return report_override_error(t, self.site, (d, m), self.span, INCOMPATIBLE);
            }
        }
        let mut pairs = ComparedPairs::default();
        self.mirror_name_clash(t, &mut pairs);
        self.wait_for_context_results(t, &pairs);
    }

    /// Notes an error (E120) when the method a companion object gets as its class's mirror clashes
    /// with one of its methods (`mirror_clash`), one of `pairs`.
    pub fn mirror_name_clash(&self, t: &mut Typer<'_>, pairs: &mut ComparedPairs) {
        if !t.u.is_module_class(self.cls) {
            return;
        }
        let Some(mirror) = t.companion_mirror(self.cls) else { return };
        if mirror.name == nme::FROM_PRODUCT && has_mono_type(t, self.cls) {
            return;
        }
        let Some(&m) = t.u.decls_named(mirror.mirror, mirror.name).first() else { return };
        let existing = t.existing_mirror_method(self.cls, &mirror);
        let synthesized = existing.is_none().then(|| synthesized_erasure(t, &mirror));
        if let Some(d) = self.mirror_clash(t, &mirror, (m, synthesized), pairs) {
            let message = self.double_definition_error(t, d, m);
            t.name_clash_error(self.span, message);
        }
    }

    /// The own or inherited method of the class with which `m`, the mirror's method, clashes
    /// (E120): it has the same run-time name and the erased signature of `m` or of
    /// `synthesized`, the erasure of the method the mirror gets, and does not match `m`, as
    /// `ordinal(x: Any)` of `trait O` in `object K extends O` for sealed `K`, `ordinal(x: K[Int]):
    /// Int` in `object K` for sealed `K[T]`, or `fromProduct(p: P)` of `trait B[P <: Product]` in
    /// `object C extends B[Product & Serializable]`. The class deriving from the mirror class
    /// already has `m` checked as its other members. Compares the methods in `pairs`.
    fn mirror_clash(
        &self,
        t: &mut Typer<'_>,
        mirror: &CompanionMirror,
        (m, synthesized): (SymbolId, Option<ErasedMethod>),
        pairs: &mut ComparedPairs,
    ) -> Option<SymbolId> {
        if self.bases.contains(&mirror.mirror) {
            return None;
        }
        let erased = t.u.erased_method(m);
        let classes: Vec<SymbolId> = std::iter::once(self.cls).chain(self.bases.iter().copied()).collect();
        for c in classes {
            let decls = t.u.symbol(c).decls.clone();
            for d in decls {
                let s = t.u.symbol(d);
                if s.kind != Kind::Def || s.run_name() != mirror.name || !at_run_time(t.u, d) {
                    continue;
                }
                t.complete(d);
                t.complete_erased_classes(d);
                if !pairs.contain(t, d, m) || !pairs.same_name(t, d, m) {
                    continue;
                }
                let own = pairs.erasure(t, d);
                let same = own == erased || synthesized.as_ref() == Some(&own);
                if same && !t.matches_mirror_method(self.cls, mirror, d) {
                    return Some(d);
                }
            }
        }
        None
    }
}

/// Erases the method `mirror` gives the object when it has none: `ordinal(x: K[?]): Int` erases
/// to `(K)Int`.
fn synthesized_erasure(t: &mut Typer<'_>, mirror: &CompanionMirror) -> ErasedMethod {
    let binder = t.u.fresh_binder();
    let name = t.u.intern_name(&name_kinds::synthetic_param(0));
    let info = t.u.intern_method(binder, &[(name, mirror.param)], mirror.result, false, false);
    t.u.erased_method_type(info)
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
