// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportSuggestions.scala

use super::super::super::Typer;
use super::super::views::root_classes::{library_objects, object_class};
use super::ImportSuggestions;
use crate::ctx::Level;
use crate::defn::{is_pseudo_union_module, type_ref};
use names::nme;
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, TypeId, Universe};

/// The packages whose members dotty's suggestions leave out.
const SKIPPED_PACKAGES: &[&str] = &["", nme::EMPTY_PACKAGE, "java", "java.lang"];
/// The object of the root imports, which dotty's suggestions leave out.
const PREDEF: &str = "scala.Predef$";

/// An object whose implicit members dotty's suggestions try.
pub struct Root {
    pub class: SymbolId,
    /// The path to the object if it is static.
    pub prefix: Option<TypeId>,
    /// Whether dotty searches it whatever it loaded before.
    pub certain: bool,
}

impl ImportSuggestions {
    /// Finds the objects dotty's `suggestionRoots` gives, with the nested objects of each: those
    /// of the enclosing classes and packages, of the unit's packages, on the imported paths, of
    /// the `scala` package and of the packages of the searched class; the objects of `scala`'s
    /// subpackages and of the packages under the searched class's outermost package as
    /// uncertain, since dotty searches a package only once it has completed it.
    /// `None` if an import is not known yet.
    pub fn roots(&self, t: &mut Typer<'_>) -> Option<Vec<Root>> {
        let mut certain = Vec::new();
        let enclosing: Vec<SymbolId> =
            std::iter::successors(Some(self.ctx.owner), |&o| t.u.symbol(o).owner).collect();
        for o in enclosing {
            match t.u.symbol(o).kind {
                Kind::Package => add_package_objects(t.u, o, &mut certain)?,
                Kind::Class => {
                    t.complete(o);
                    for base in t.u.linearization(o) {
                        certain
                            .extend(t.u.decls(base).ok()?.into_iter().filter_map(|d| object_class(t.u, d)));
                    }
                }
                _ => {}
            }
        }
        self.imported_roots(t, &mut certain)?;
        let mut packages: FxHashSet<SymbolId> =
            t.syms.by_tree.values().filter_map(|&s| t.u.symbol(s).owner).collect();
        let searched: Vec<SymbolId> =
            std::iter::successors(t.u.symbol(self.class).owner, |&o| t.u.symbol(o).owner).collect();
        packages.extend(&searched);
        packages.insert(t.u.package("scala")?);
        for p in packages {
            add_package_objects(t.u, p, &mut certain)?;
        }
        let mut uncertain = Vec::new();
        library_objects(t.u, &mut uncertain)?;
        let top = searched.iter().rev().find(|&&p| t.u.symbol(p).kind == Kind::Package && p != t.u.root());
        if let Some(&top) = top {
            add_package_tree_objects(t.u, top, &mut uncertain)?;
        }
        nested_roots(t, certain, uncertain)
    }

    /// Adds the classes of the objects on the paths the imports of the context import from, and
    /// of the objects of the packages on them, to `out`; `None` if one is not known yet.
    fn imported_roots(&self, t: &mut Typer<'_>, out: &mut Vec<SymbolId>) -> Option<()> {
        let mut level = Some(self.ctx.level);
        while let Some(l) = level {
            if let Level::Import(i) = *t.levels.get(l) {
                let info = t.import_info(i)?;
                let (qual, root_import) = (info.qual, info.expr.is_none());
                let site = t.import_site(qual)?;
                let path = std::iter::successors(Some(site), |&o| t.u.symbol(o).owner);
                for s in path.collect::<Vec<_>>().into_iter().filter(|_| !root_import) {
                    match t.u.symbol(s).kind {
                        Kind::Package => add_package_objects(t.u, s, out)?,
                        _ if t.u.is_module_class(s) => out.push(s),
                        _ => out.extend(object_class(t.u, s)),
                    }
                }
            }
            level = t.levels.outer(l);
        }
        Some(())
    }

    /// Finds the classes whose members the imports of the context import, but for the root
    /// imports: an imported object's, or the package objects of an imported package, whose givens
    /// dotty's message names as not imported with `import given` rather than suggesting imports;
    /// `None` if an import is not known yet.
    pub fn import_sources(&self, t: &mut Typer<'_>) -> Option<Vec<SymbolId>> {
        let (mut out, mut level) = (Vec::new(), Some(self.ctx.level));
        while let Some(l) = level {
            if let Level::Import(i) = *t.levels.get(l) {
                let info = t.import_info(i)?;
                let (qual, root_import) = (info.qual, info.expr.is_none());
                let site = t.import_site(qual)?;
                match t.u.symbol(site).kind {
                    _ if root_import => {}
                    Kind::Package => out.extend(t.u.package_objects(site).ok()?),
                    _ if t.u.is_module_class(site) => out.push(site),
                    _ => out.push(object_class(t.u, site)?),
                }
            }
            level = t.levels.outer(l);
        }
        Some(out)
    }
}

/// Adds the classes of the objects package `p` declares to `out`, unless dotty leaves its members
/// out; `None` if its files cannot be read.
fn add_package_objects(u: &mut Universe, p: SymbolId, out: &mut Vec<SymbolId>) -> Option<()> {
    if u.symbol(p).kind != Kind::Package || SKIPPED_PACKAGES.contains(&u.full_name(p).as_str()) {
        return Some(());
    }
    out.extend(u.decls(p).ok()?.into_iter().filter_map(|d| object_class(u, d)));
    Some(())
}

/// Adds the classes of the objects of package `p` and of its subpackages to `out`, as
/// `add_package_objects` does for each; `None` if the files of one cannot be read.
fn add_package_tree_objects(u: &mut Universe, p: SymbolId, out: &mut Vec<SymbolId>) -> Option<()> {
    let mut packages = vec![p];
    while let Some(p) = packages.pop() {
        add_package_objects(u, p, out)?;
        packages.extend(u.decls(p).ok()?.into_iter().filter(|&d| u.symbol(d).kind == Kind::Package));
    }
    Some(())
}

/// The roots `certain` and `uncertain` with the objects nested in each, an object reached both
/// ways certain; objects named with a `$`, `Predef` and Scala.js's `js.|` left out; `None` if the
/// files of one cannot be read.
fn nested_roots(t: &mut Typer<'_>, certain: Vec<SymbolId>, uncertain: Vec<SymbolId>) -> Option<Vec<Root>> {
    let mut seen = FxHashSet::default();
    let mut out = Vec::new();
    for (start, sure) in [(certain, true), (uncertain, false)] {
        let mut work = start;
        work.reverse();
        while let Some(c) = work.pop() {
            let module = t.u.source_module(c);
            let named = module.is_some_and(|m| !t.u.symbol(m).name.contains('$'));
            if !seen.insert(c) || !named || t.u.full_name(c) == PREDEF || is_pseudo_union_module(t.u, c) {
                continue;
            }
            t.complete(c);
            for base in t.u.linearization(c) {
                work.extend(t.u.decls(base).ok()?.into_iter().filter_map(|d| object_class(t.u, d)));
            }
            let prefix = module.filter(|&m| t.u.is_static_symbol(m)).map(|m| type_ref(t.u, m));
            out.push(Root { class: c, prefix, certain: sure });
        }
    }
    Some(out)
}
