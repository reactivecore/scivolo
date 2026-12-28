// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractAPI.scala
//! The part of a class's API that sbt's test discovery reads (dotty's `ExtractAPI`): its names,
//! kind, access, base classes and annotations, and its annotated and `main` methods.

use super::Gen;
use super::descriptors::method_descriptor;
use lower::Lower;
use names::nme;
use tasty::tags::{ABSTRACT, PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified, TRAIT};
use tasty::{Kind, SymbolId};
use typer::protected_access::is_java_static;

/// The descriptor of a `main` method the JVM starts.
pub const MAIN_DESCRIPTOR: &str = "([Ljava/lang/String;)V";

/// What sbt's incremental compiler Zinc knows of a class that is not local: its name in Scala
/// (dotty's `classNameAsString`), and the API of the class or object it is generated for, none
/// for an object's mirror class, which shares the object's.
pub struct NonLocal {
    pub name: String,
    pub api: Option<ClassApi>,
}

/// Whether a class is a class, a trait or an object (Zinc's `DefinitionType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApiKind {
    Class,
    Trait,
    Module,
}

/// The API of a class that test discovery reads: whether it is top-level, public and abstract,
/// the full names of its base classes in linearization order, itself left out, of its annotation
/// classes, and its methods that carry annotations or are a `main`.
pub struct ClassApi {
    pub kind: ApiKind,
    pub top_level: bool,
    pub public: bool,
    pub is_abstract: bool,
    pub bases: Vec<String>,
    pub annotations: Vec<String>,
    pub defs: Vec<DefApi>,
}

/// A method of a class's API: its name, whether it is public, whether it is a `main` (public,
/// concrete, `(Array[String]): Unit`), and the full names of its annotation classes.
pub struct DefApi {
    pub name: String,
    pub public: bool,
    pub main: bool,
    pub annotations: Vec<String>,
}

impl Gen<'_, '_> {
    /// Determines what Zinc knows of class `sym` (`non_local`).
    pub fn non_local(&mut self, sym: SymbolId) -> Option<NonLocal> {
        non_local(self.l, sym)
    }
}

/// Determines what Zinc knows of class `sym` of lowered unit `l`, for any backend; none for a
/// local class (dotty's `isLocal` before local classes are lifted).
pub fn non_local(l: &mut Lower, sym: SymbolId) -> Option<NonLocal> {
    if is_local(l, sym) {
        return None;
    }
    let u = &mut *l.u;
    let kind = match (u.is_module_class(sym), u.symbol(sym).flags.has(TRAIT)) {
        (true, _) => ApiKind::Module,
        (false, true) => ApiKind::Trait,
        (false, false) => ApiKind::Class,
    };
    let top_level = u.symbol(sym).owner.is_some_and(|o| u.symbol(o).kind == Kind::Package);
    let is_abstract = kind == ApiKind::Trait || u.symbol(sym).flags.has(ABSTRACT);
    let bases = u.linearization(sym).into_iter().skip(1).map(|b| type_name(u, b)).collect();
    let defs = api_defs(l, sym, kind);
    let u = &mut *l.u;
    let annotations = annotation_names(u, sym);
    let api = ClassApi { kind, top_level, public: is_public(u, sym), is_abstract, bases, annotations, defs };
    Some(NonLocal { name: scala_name(u, sym), api: Some(api) })
}

/// Determines whether a term of lowered unit `l` owns `sym` directly or through classes, before
/// local classes were lifted (dotty's `isLocal` at erasure).
pub fn is_local(l: &Lower, sym: SymbolId) -> bool {
    let mut s = sym;
    while let Some(o) = l.original_owner(s) {
        match l.u.symbol(o).kind {
            Kind::Package => return false,
            k if k.is_term() => return true,
            _ => s = o,
        }
    }
    false
}

/// The methods of class `c` of kind `kind`, declared and inherited from bases not of Scala 2,
/// that carry annotations or are a `main`, but an object's constructor and Java's `static` ones (dotty's
/// `apiClassStructure`).
fn api_defs(l: &mut Lower, c: SymbolId, kind: ApiKind) -> Vec<DefApi> {
    let declared = l.u.symbol(c).decls.clone();
    let mut members = declared.clone();
    for base in l.u.linearization(c).into_iter().skip(1) {
        if l.u.is_scala2(base) {
            continue;
        }
        let inherited = l.u.symbol(base).decls.clone();
        let kept = inherited.into_iter().filter(|&m| !l.u.symbol(m).flags.has(PRIVATE));
        let kept: Vec<SymbolId> = kept.filter(|m| !declared.contains(m)).collect();
        let java = l.u.may_be_java(base);
        members.extend(kept.into_iter().filter(|&m| !java || !is_java_static(l.u, m)));
    }
    let mut out = Vec::new();
    for m in members {
        let constructor = l.u.is_constructor(m);
        if l.u.symbol(m).kind != Kind::Def || constructor && kind == ApiKind::Module {
            continue;
        }
        let concrete = lower::has_body(l, m) || l.u.is_concrete_classfile_member(m);
        let u = &mut *l.u;
        let annotations = annotation_names(u, m);
        let public = is_public(u, m);
        let main =
            u.symbol(m).name == nme::MAIN && public && concrete && method_descriptor(u, m) == MAIN_DESCRIPTOR;
        if main || !annotations.is_empty() {
            out.push(DefApi { name: u.symbol(m).name.clone(), public, main, annotations });
        }
    }
    out
}

/// Determines the full name of class `c` in Scala, an object's without the `$` of its class
/// (dotty's `classNameAsString`): `p.O$.C` for class `C` of object `p.O`.
pub fn scala_name(u: &tasty::Universe, c: SymbolId) -> String {
    let full = u.full_name(c);
    full.strip_suffix('$').unwrap_or(&full).to_owned()
}

/// The path of class `c` as Zinc's `Discovery.simpleName` reads it from a type: `p.O.C` for class
/// `C` of object `p.O`.
fn type_name(u: &tasty::Universe, c: SymbolId) -> String {
    scala_name(u, c).replace("$.", ".")
}

/// Whether `s` is public: neither private nor protected, qualified or not (dotty's `apiAccess`).
fn is_public(u: &tasty::Universe, s: SymbolId) -> bool {
    let flags = u.symbol(s).flags;
    ![PRIVATE, PROTECTED, PRIVATEqualified, PROTECTEDqualified].iter().any(|&f| flags.has(f))
}

/// The full names of the annotation classes on `s`, in its TASTy or recorded in this run.
fn annotation_names(u: &mut tasty::Universe, s: SymbolId) -> Vec<String> {
    let classes = match u.symbol(s).tree {
        Some(_) => u.tasty_annotations(s),
        None => u.annotations(s).to_vec(),
    };
    classes.into_iter().map(|c| u.full_name(c)).collect()
}
