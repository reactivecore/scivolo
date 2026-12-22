// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! What a definition is, as the unused checks ask it (dotty's `isEffectivelyPrivate`,
//! `isEffectivelyOverride`, `isSerializationSupport`, `isMarkerTrait`).

use crate::Typer;
use names::nme;
use syntax::ast::flags as f;
use tasty::SymbolId;

/// The annotation that marks a definition as unused on purpose.
pub const UNUSED: &str = "scala.annotation.unused";

/// The annotation of deprecated definitions.
pub const DEPRECATED: &str = "scala.deprecated";

/// The methods of Java serialization a class may define.
const SERIALIZATION: [&str; 5] =
    ["readResolve", "readObject", "readObjectNoData", "writeObject", "writeReplace"];

/// The base class of annotations.
const ANNOTATION: &str = "scala.annotation.Annotation";

/// The class of `CanEqual` instances.
const CAN_EQUAL: &str = "scala.CanEqual";

/// Whether `s` is private, but a class parameter, or a member of an anonymous class that
/// overrides nothing (dotty's `isEffectivelyPrivate`).
pub fn is_effectively_private(typer: &mut Typer, s: SymbolId) -> bool {
    let flags = typer.syms.flags_of(s);
    if flags.is(f::PRIVATE) && !flags.is(f::PARAM_ACCESSOR) {
        return true;
    }
    let owner = typer.u.symbol(s).owner;
    owner.is_some_and(|o| is_anonymous_class(typer, o)) && !is_effectively_override(typer, s)
}

/// Whether member `s` is `override` or a base class of its owner has a member of its name
/// (dotty's `isEffectivelyOverride`, by name only).
pub fn is_effectively_override(typer: &mut Typer, s: SymbolId) -> bool {
    if typer.syms.flags_of(s).is(f::OVERRIDE) {
        return true;
    }
    if typer.u.is_constructor(s) {
        return false;
    }
    let Some(owner) = typer.u.symbol(s).owner.filter(|&o| typer.u.is_class(o)) else { return false };
    let name = typer.u.symbol(s).name.clone();
    let mut bases = typer.u.linearization(owner);
    bases.extend(typer.u.self_type_bases(owner));
    bases.retain(|&b| b != owner);
    bases.into_iter().any(|b| {
        let found = typer.u.decls_named(b, name.as_str());
        found.into_iter().any(|m| !typer.u.symbol(m).is_private())
    }) || name == nme::APPLY && is_named(typer, owner, "PolyFunction")
}

/// Whether `c` is an anonymous class.
pub fn is_anonymous_class(typer: &Typer, c: SymbolId) -> bool {
    typer.u.is_class(c) && typer.u.symbol(c).name.contains("$anon")
}

/// Whether `c` or a base class of it has simple name `name`.
fn is_named(typer: &mut Typer, c: SymbolId, name: &str) -> bool {
    typer.u.linearization(c).into_iter().any(|b| typer.u.symbol(b).name == name)
}

/// Whether method `s` is one of Java serialization (dotty's `isSerializationSupport`).
pub fn is_serialization_support(typer: &Typer, s: SymbolId) -> bool {
    let sym = typer.u.symbol(s);
    sym.kind == tasty::Kind::Def && SERIALIZATION.contains(&sym.name.as_str())
}

/// Whether `s` is annotated with the annotation class of full name `full`.
pub fn has_annotation(typer: &mut Typer, s: SymbolId, full: &str) -> bool {
    let annots = typer.tpd.annotations(s).to_vec();
    let found = annots.into_iter().any(|a| {
        let tpe = typer.tpd.get(a).tpe;
        tpe.is_some_and(|t| typer.u.is_class_named(t, full))
    });
    found || typer.u.is_annotated(s, full)
}

/// Whether the type of `s` is a `CanEqual`, whose uses by `==` the trees do not show.
pub fn is_can_equal(typer: &mut Typer, s: SymbolId) -> bool {
    let info = typer.u.info(s);
    let result = typer.final_result(info);
    let class = typer.u.class_symbol(result);
    class.is_some_and(|c| is_full_named(typer, c, CAN_EQUAL))
}

/// Whether `m` is the constructor of an annotation class.
pub fn is_annotation_constructor(typer: &mut Typer, m: SymbolId) -> bool {
    let owner = typer.u.symbol(m).owner;
    typer.u.is_constructor(m) && owner.is_some_and(|c| is_full_named(typer, c, ANNOTATION))
}

/// Whether class `c` or a base class of it has full name `full`.
fn is_full_named(typer: &mut Typer, c: SymbolId, full: &str) -> bool {
    typer.u.linearization(c).into_iter().any(|b| typer.u.full_name(b) == full)
}

/// Whether class `c` has no term members but those of `Any` and `AnyRef`: a type class without
/// methods, as `NotGiven` (dotty's `isMarkerTrait`).
pub fn is_marker_trait(typer: &mut Typer, c: SymbolId) -> bool {
    let defn = typer.u.defn();
    let top = [defn.any, defn.object, defn.matchable];
    let bases = typer.u.linearization(c);
    bases.into_iter().filter(|b| !top.contains(b)).all(|b| {
        let decls = typer.u.decls(b).unwrap_or_default();
        decls.into_iter().all(|d| !typer.u.symbol(d).is_term() || typer.u.is_constructor(d))
    })
}

/// Whether method `m` may be a program's `main` method, by its name (dotty's `isMainMethod`, by
/// name only).
pub fn is_main_method(typer: &Typer, m: SymbolId) -> bool {
    typer.u.symbol(m).name == "main"
}
