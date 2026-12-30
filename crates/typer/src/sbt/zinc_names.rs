// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractDependencies.scala
//   compiler/src/dotty/tools/dotc/sbt/package.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The names Zinc knows classes and used names by.

use names::nme;
use tasty::{Kind, SymbolId, Universe};

/// The qualified name of `s` as dotty's `fullName` gives it: the root and empty package left out,
/// each term among the owners as a `_$` before the name (`p.C._$Local` for class `Local` of a
/// method of `p.C`).
fn full_name(u: &Universe, s: SymbolId) -> String {
    let name = &u.symbol(s).name;
    let Some(mut owner) = u.symbol(s).owner else { return name.clone() };
    let mut filler = String::new();
    while !matches!(u.symbol(owner).kind, Kind::Class | Kind::Package) {
        filler.push_str(names::name_kinds::TERM_FILLER);
        let Some(o) = u.symbol(owner).owner else { break };
        owner = o;
    }
    let effective_root = owner == u.root() || u.symbol(owner).name == nme::EMPTY_PACKAGE;
    match effective_root {
        true => format!("{filler}{name}"),
        false => format!("{}.{filler}{name}", full_name(u, owner)),
    }
}

/// The name Zinc knows class `c` by, an object's without its class's `$` (dotty's
/// `classNameAsString`): `p.O$.C` for class `C` of object `p.O`.
pub fn class_name(u: &Universe, c: SymbolId) -> String {
    let full = full_name(u, c);
    full.strip_suffix('$').unwrap_or(&full).to_owned()
}

/// The name Zinc knows class `c` of a Java source by: its owner classes' names and its own,
/// joined by dots (dotty's `javaClassNameAsString`).
pub fn java_class_name(u: &Universe, c: SymbolId) -> String {
    match u.symbol(c).owner {
        Some(o) if u.symbol(o).kind == Kind::Class => {
            let name = &u.symbol(c).name;
            format!("{}.{}", java_class_name(u, o), name.strip_suffix('$').unwrap_or(name))
        }
        _ => class_name(u, c),
    }
}

/// The binary name of class `c` of the class path, a Java class's object's that of the class,
/// `c` being the JDK's if `jdk` (dotty's `binaryClassName`).
pub fn binary_class_name(u: &Universe, c: SymbolId, jdk: bool) -> String {
    let name = u.binary_name(c);
    match u.is_module_class(c) && (jdk || u.is_java_defined(c)) {
        true => name.strip_suffix('$').unwrap_or(&name).to_owned(),
        false => name,
    }
}

/// The name sbt records for a use of `s` (dotty's `zincMangledName`): a constructor's
/// `p;C;init;`, else its name without a last `$` (an object's class's, `$asInstanceOf$`) but a
/// fresh name's `$1$`; a type's if the second is set.
pub fn zinc_name(u: &Universe, s: SymbolId) -> (String, bool) {
    let sym = u.symbol(s);
    if u.is_constructor(s) {
        let owner = sym.owner.map(|o| full_name(u, o)).unwrap_or_default();
        return (format!("{};init;", owner.replace('.', ";")), false);
    }
    let name = match sym.name.strip_suffix('$') {
        Some(stripped) if !stripped.is_empty() && !is_fresh(stripped) => stripped,
        _ => &sym.name,
    };
    (name.to_owned(), sym.kind.is_type())
}

/// Whether `name` with a `$` after it is a fresh name without prefix, `$1` of `$1$` (dotty's
/// `UniqueName` of an empty name).
fn is_fresh(name: &str) -> bool {
    name.strip_prefix('$').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}
