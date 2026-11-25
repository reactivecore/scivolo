// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractAPI.scala
//! The part of a class's API that sbt's test discovery reads (dotty's `ExtractAPI`): its names,
//! kind, access, base classes and annotations, and its annotated and `main` methods.

use super::Gen;
use super::descriptors::method_descriptor;
use tasty::tags::{ABSTRACT, PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified, TRAIT};
use tasty::{Kind, SymbolId};
use typer::tpd::{List, Tree};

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
    /// Determines what Zinc knows of class `sym` with body `body`; none for a local class (dotty's
    /// `isLocal` before local classes are lifted).
    pub fn non_local(&mut self, sym: SymbolId, body: List) -> Option<NonLocal> {
        if self.is_local(sym) {
            return None;
        }
        let u = &mut *self.l.u;
        let kind = match (u.is_module_class(sym), u.symbol(sym).flags.has(TRAIT)) {
            (true, _) => ApiKind::Module,
            (false, true) => ApiKind::Trait,
            (false, false) => ApiKind::Class,
        };
        let top_level = u.symbol(sym).owner.is_some_and(|o| u.symbol(o).kind == Kind::Package);
        let is_abstract = kind == ApiKind::Trait || u.symbol(sym).flags.has(ABSTRACT);
        let bases = u.linearization(sym).into_iter().skip(1).map(|b| scala_name(u, b)).collect();
        let concrete = self.concrete_methods(body);
        let defs = self.api_defs(sym, &concrete);
        let u = &mut *self.l.u;
        let annotations = annotation_names(u, sym);
        let api =
            ClassApi { kind, top_level, public: is_public(u, sym), is_abstract, bases, annotations, defs };
        Some(NonLocal { name: scala_name(u, sym), api: Some(api) })
    }

    /// The methods with a body among the statements of class body `body`.
    fn concrete_methods(&self, body: List) -> Vec<SymbolId> {
        let stats = self.l.tpd.items(body).to_vec();
        let concrete =
            stats.into_iter().filter(|&s| matches!(self.l.tpd.tree(s), Tree::DefDef { rhs: Some(_), .. }));
        concrete.filter_map(|s| self.l.tpd.sym(s)).collect()
    }

    /// The methods of class `c`, declared and inherited, that carry annotations or are a `main`;
    /// `concrete` the declared ones with a body.
    fn api_defs(&mut self, c: SymbolId, concrete: &[SymbolId]) -> Vec<DefApi> {
        let u = &mut *self.l.u;
        let declared = u.symbol(c).decls.clone();
        let mut members = declared.clone();
        for base in u.linearization(c).into_iter().skip(1) {
            let inherited = u.symbol(base).decls.clone();
            let kept = inherited.into_iter().filter(|&m| !u.symbol(m).flags.has(PRIVATE));
            members.extend(kept.filter(|m| !declared.contains(m)));
        }
        let mut out = Vec::new();
        for m in members {
            if u.symbol(m).kind != Kind::Def || u.is_constructor(m) {
                continue;
            }
            let annotations = annotation_names(u, m);
            let concrete = concrete.contains(&m) || u.body(m).is_some() || u.is_concrete_classfile_member(m);
            let public = is_public(u, m);
            let main = u.symbol(m).name == "main"
                && public
                && concrete
                && method_descriptor(u, m) == MAIN_DESCRIPTOR;
            if main || !annotations.is_empty() {
                out.push(DefApi { name: u.symbol(m).name.clone(), public, main, annotations });
            }
        }
        out
    }
}

/// Determines the full name of class `c` as Scala names it, an object's without its `$` (dotty's
/// `classNameAsString`).
pub fn scala_name(u: &tasty::Universe, c: SymbolId) -> String {
    let full = u.full_name(c);
    full.strip_suffix('$').unwrap_or(&full).replace("$.", ".")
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
