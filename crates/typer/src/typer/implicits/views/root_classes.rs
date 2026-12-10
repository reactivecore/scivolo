// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportSuggestions.scala
//! The classes and objects whose members dotty's import suggestions and implicit views may find.

use super::super::super::Typer;
use crate::symbols::Completion;
use names::nme;
use syntax::ast::Tree;
use tasty::tags::OBJECT;
use tasty::{Kind, SymbolId, Universe};

/// The script classes and the objects their base classes declare, given an `owner` only the
/// objects and the classes enclosing it, each completed first as dotty's `ensureCompleted` does
/// where `owner` is given or in the code of `typeChecks`; `None` if the parents of one are not
/// known yet.
pub fn script_classes(t: &mut Typer<'_>, owner: Option<SymbolId>) -> Option<Vec<SymbolId>> {
    let mut script: Vec<SymbolId> = t.syms.flags.keys().copied().collect();
    script.extend(t.syms.by_tree.values().copied());
    script.retain(|&s| t.u.symbol(s).kind == Kind::Class);
    if let Some(o) = owner {
        let enclosing: Vec<SymbolId> = std::iter::successors(Some(o), |&c| t.u.symbol(c).owner).collect();
        script.retain(|&s| t.u.is_module_class(s) || enclosing.contains(&s));
    }
    let mut out = Vec::new();
    for s in script {
        let pending = matches!(t.syms.completions.get(&s), Some(Completion::Pending { .. }));
        if (owner.is_some() || t.checked_code.is_some()) && pending && t.u.parents(s).is_empty() {
            t.complete(s);
        }
        if t.u.parents(s).is_empty() && has_parent_trees(t, s) {
            return None;
        }
        out.push(s);
        for base in t.u.linearization(s) {
            let decls = t.u.decls(base).ok()?;
            out.extend(decls.into_iter().filter_map(|d| object_class(t.u, d)));
        }
    }
    Some(out)
}

/// Adds the classes of the top-level objects of the `scala` packages but Scala Native's to `out`.
pub fn library_objects(u: &mut Universe, out: &mut Vec<SymbolId>) -> Option<()> {
    let mut packages = vec![u.package("scala")?];
    while let Some(p) = packages.pop() {
        for d in u.decls(p).ok()? {
            match u.symbol(d).kind {
                Kind::Package if u.full_name(d) != SCALA_NATIVE => packages.push(d),
                _ => out.extend(object_class(u, d)),
            }
        }
    }
    Some(())
}

/// Adds the classes of the objects of every package of the class path to `out`, those of the
/// empty package, of `java` and `java.lang` and under `java` left out as dotty's `rootsStrictlyIn`
/// does, and Scala Native's as by `library_objects`: the objects dotty's import suggestions may
/// search, since it searches every package that anything has completed; `None` if the files of
/// one cannot be read.
pub fn class_path_objects(u: &mut Universe, out: &mut Vec<SymbolId>) -> Option<()> {
    let mut packages = vec![u.root()];
    while let Some(p) = packages.pop() {
        let unsearched = SKIPPED_PACKAGES.contains(&u.full_name(p).as_str());
        for d in u.decls(p).ok()? {
            match u.symbol(d).kind {
                Kind::Package if !matches!(u.full_name(d).as_str(), JAVA | SCALA_NATIVE) => packages.push(d),
                Kind::Package => {}
                _ if unsearched => {}
                _ => out.extend(object_class(u, d)),
            }
        }
    }
    Some(())
}

/// The packages whose members dotty's import suggestions leave out.
pub const SKIPPED_PACKAGES: &[&str] = &["", nme::EMPTY_PACKAGE, JAVA, "java.lang"];
/// The package whose subpackages dotty's import suggestions search only if imported or enclosing.
const JAVA: &str = "java";
/// Scala Native's package of the Scala library, which the suggestions' roots leave out.
const SCALA_NATIVE: &str = "scala.scalanative";

/// Whether script class `c`, its parents not entered yet, has parents written or may have.
fn has_parent_trees(t: &Typer<'_>, c: SymbolId) -> bool {
    let tree = match t.syms.completions.get(&c) {
        Some(&Completion::Pending { tree, .. } | &Completion::Completing(tree)) => tree,
        _ => return false,
    };
    let Tree::TypeDef { rhs, .. } = *t.ast.tree(tree) else { return true };
    !matches!(*t.ast.tree(rhs), Tree::Template { parents_or_derived, derived: None, .. }
        if t.ast.items(parents_or_derived).is_empty())
}

/// The class of `d` if it is an object.
pub fn object_class(u: &mut Universe, d: SymbolId) -> Option<SymbolId> {
    let sym = u.symbol(d);
    if sym.kind == Kind::Val && sym.flags.has(OBJECT) { u.module_class(d) } else { None }
}
