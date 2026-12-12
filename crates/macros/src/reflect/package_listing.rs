// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymbolLoaders.scala
//! The declarations of a package in dotty's order (`Symbol.declarations`, `declaredFields`,
//! `declaredTypes`, `memberTypes`): what its package loader enters for the files of the class
//! path.

use super::package_members::LISTED;
use super::package_values::Seen;
use super::{Fallible, Refusal};
use crate::host::Host;
use names::nme;
use std::collections::HashSet;
use tasty::{Kind, SymbolId};

/// The refusal of a package whose files fail to load.
const UNLOADED: Refusal = Refusal::gap("the declarations of a package whose files fail to load");

impl Host {
    /// Lists the declarations of package `p` of kind `what` (`all`, `fields`, `types`) as
    /// dotty's `PackageLoader.doComplete` enters them for a directory of the class path, its
    /// files sorted by name: for each class file `C` not of a nested class, the class `C`, the
    /// object `C` and its class `C$`; then the one subpackage; then the same for the files of
    /// nested classes (`Outer$Inner`, `pkg$package`). Of these, those without a definition (the
    /// class `M` of an object `M`, the object of a trait, `Outer$Inner`) are stubs; the object of
    /// a class without one is its constructor proxy. A package `Symbol.required*` made has none.
    ///
    /// Refuses the root and the empty package, a package of a jar, of the JDK or of several
    /// directories, a package of several subpackages, whose order dotty takes from a hash set,
    /// one with a Java class file, and one with a definition no file of its directory has, as one
    /// of the run's sources.
    pub fn package_listing(&mut self, p: SymbolId, what: &str) -> Fallible<Vec<Seen>> {
        let Some(pkg) = self.declaring_package(p) else { return Ok(Vec::new()) };
        if pkg == self.u.root() || !matches!(what, "all" | "fields" | "types") {
            return Err(LISTED);
        }
        let files = self.u.package_files(pkg).ok_or(LISTED)?;
        let mut listed = Vec::new();
        for flat in [false, true] {
            let mut names = Vec::new();
            for (stem, tasty) in files.stems.iter().filter(|(s, _)| is_flat(s) == flat) {
                match stem.strip_suffix('$') {
                    None if !flat && !tasty => return Err(LISTED),
                    None => names.push(stem.clone()),
                    Some(c) if !files.stems.iter().any(|(s, _)| s == c) => return Err(LISTED),
                    Some(_) => {}
                }
            }
            for name in names {
                listed.extend(self.loader_entries(pkg, &name)?);
            }
            if !flat {
                listed.extend(self.subpackage(pkg, &files.packages)?);
            }
        }
        self.all_listed(pkg, &listed)?;
        let wanted = |u: &tasty::Universe, s: &Seen| match what {
            "fields" => s.package_value || u.symbol(s.sym).kind == Kind::Val,
            "types" => !s.package_value && u.symbol(s.sym).kind.is_type(),
            _ => true,
        };
        Ok(listed.into_iter().filter(|s| wanted(&self.u, s)).collect())
    }

    /// The class, object and object class that dotty's package loader enters into package `pkg`
    /// for the file `name`: the definitions, the constructor proxy, else stubs.
    fn loader_entries(&mut self, pkg: SymbolId, name: &str) -> Fallible<[Seen; 3]> {
        let mut decls = self.u.decl(pkg, name).map_err(|_| UNLOADED)?;
        decls.retain(|&d| self.u.symbol(d).owner == Some(pkg));
        let class = decls.iter().copied().find(|&d| self.u.is_class(d) && !self.u.is_module_class(d));
        let module = decls.iter().copied().find(|&d| self.u.is_module(d));
        let module = module.or_else(|| class.and_then(|c| self.reflect().constructor_proxy(c)));
        let module_class = module.and_then(|m| {
            let info = self.u.info(m);
            self.u.module_class(m).or_else(|| self.u.class_symbol(info))
        });
        let class = class.unwrap_or_else(|| self.loader_stub(pkg, name, Kind::Class, false));
        let module = module.unwrap_or_else(|| self.loader_stub(pkg, name, Kind::Val, true));
        let object_class = tasty::module_class_name(name);
        let module_class =
            module_class.unwrap_or_else(|| self.loader_stub(pkg, &object_class, Kind::Class, true));
        Ok([class, module, module_class].map(|sym| Seen { sym, package_value: false }))
    }

    /// The subpackage of package `pkg` among `packages`, the subdirectories of its directory;
    /// refused for several, whose order dotty takes from a hash set.
    fn subpackage(&mut self, pkg: SymbolId, packages: &[String]) -> Fallible<Option<Seen>> {
        match packages {
            [] => Ok(None),
            [name] => {
                let found = self.u.decl(pkg, name).map_err(|_| UNLOADED)?;
                let sub = found.into_iter().find(|&d| self.u.symbol(d).kind == Kind::Package);
                Ok(Some(Seen { sym: sub.ok_or(LISTED)?, package_value: true }))
            }
            _ => Err(LISTED),
        }
    }

    /// Refuses package `pkg` if it declares a symbol `listed` lacks.
    fn all_listed(&mut self, pkg: SymbolId, listed: &[Seen]) -> Fallible<()> {
        let listed: HashSet<SymbolId> = listed.iter().map(|s| s.sym).collect();
        let decls = self.u.decls(pkg).map_err(|_| UNLOADED)?;
        match decls.into_iter().all(|d| listed.contains(&d)) {
            true => Ok(()),
            false => Err(LISTED),
        }
    }
}

/// Whether file name `name` is a flat name (dotty's `hasFlatName`): one with a `$` before its
/// last character, as `Outer$Inner` and `M$package`.
fn is_flat(name: &str) -> bool {
    let Some(i) = name[..name.len().saturating_sub(1)].rfind('$') else { return false };
    i + nme::TOPLEVEL_SUFFIX.len() + 1 != name.len() || !name.ends_with(nme::TOPLEVEL_SUFFIX)
}
