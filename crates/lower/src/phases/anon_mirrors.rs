// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala
//! The mirror support of the anonymous classes the typer makes for mirrors (dotty's
//! `addMirrorSupport` on an `ExtendsSumOrProductMirror` template): `Mirror.Product` with
//! `fromProduct`, or `Mirror.Sum` with `ordinal`, of the class its `MirroredMonoType` names.

use super::case_members::case_accessors;
use super::from_product::from_product;
use super::lift_names::fresh;
use super::sum_mirrors::enum_ordinal;
use super::unit_index::UnitIndex;
use crate::definitions::{Known, type_ref};
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::tpnme;
use syntax::ast::Span;
use tasty::tags::{ENUM, INLINEPROXY};
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{AnonMirror, TNodeId};

/// The parent anonymous mirror class `class` of kind `kind` gets and its members; before the
/// inline calls expand, the names of a transparent inline call's argument's `fromProduct` taken
/// a second time, as dotty's PostTyper synthesizes it in the call too.
pub fn anon_mirror_support(
    l: &mut Lower,
    unit: &UnitIndex,
    class: SymbolId,
    kind: AnonMirror,
    span: Span,
) -> Result<(SymbolId, Vec<TNodeId>)> {
    let mono = l.u.decls_named(class, tpnme::MIRRORED_MONO_TYPE).first().copied();
    let linked = mono.and_then(|m| l.u.alias_of(m)).and_then(|a| {
        let a = l.u.dealias(a);
        let a = l.u.normalized(a);
        let a = l.u.widen(a);
        class_of(l, a)
    });
    let (Some(mono), Some(linked)) = (mono, linked) else {
        return unsupported(span, "anonymous mirror of a type that is no class");
    };
    let focus = Span::synthetic(span.point(), span.point());
    let cc = l.case_classes()?;
    let this = type_ref(l.u, class);
    let this = l.u.intern_type(Type::This(this));
    let mono = l.u.intern_type(Type::Sym(Some(this), mono));
    Ok(match kind {
        AnonMirror::Product => {
            if l.before_inlining && l.u.symbol(class).owner.is_some_and(|o| has(l.u, o, INLINEPROXY)) {
                for accessor in case_accessors(l, linked) {
                    let name = l.u.symbol(accessor).name.clone();
                    fresh(l, class, &name);
                }
            }
            (cc.mirror_product, from_product(l, class, linked, (mono, true), focus)?.into_iter().collect())
        }
        AnonMirror::Sum if has(l.u, linked, ENUM) || is_java_enum(l, linked) => {
            (cc.mirror_sum, enum_ordinal(l, class, (linked, mono), focus)?.into_iter().collect())
        }
        AnonMirror::Sum => {
            let refs = (mono, super::sum_mirrors::ChildRefs::ThroughPrefix);
            let ordinal = super::sum_mirrors::ordinal(l, unit, (class, linked), refs, focus)?;
            (cc.mirror_sum, ordinal.into_iter().collect())
        }
    })
}

/// Whether class `c` derives from `java.lang.Enum`, as a Java enum does (dotty's `JavaEnum`).
fn is_java_enum(l: &mut Lower, c: SymbolId) -> bool {
    l.u.linearization(c).into_iter().any(|b| b != c && l.is_known(b, Known::JavaEnum))
}

/// The class of type `t`; of an intersection, that of the part deriving from the other's.
fn class_of(l: &mut Lower, t: TypeId) -> Option<SymbolId> {
    let Type::And(a, b) = *l.u.ty(t) else { return l.u.class_symbol(t) };
    match (class_of(l, a), class_of(l, b)) {
        (Some(a), Some(b)) if l.u.derives_from(b, a) => Some(b),
        (Some(a), Some(b)) => l.u.derives_from(a, b).then_some(a),
        (a, b) => a.or(b),
    }
}
