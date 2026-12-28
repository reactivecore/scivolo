//! References to top-level definitions that the class path lacks.

use super::{Kind, SymbolId, Universe};
use crate::types::{NameId, Type, TypeId};

impl Universe {
    /// Records that `prefix.name` refers to nothing, if `prefix` is a package.
    pub fn note_unresolved(&mut self, prefix: TypeId, name: NameId) {
        let package = match *self.types.get(prefix) {
            Type::This(c) => c,
            _ => prefix,
        };
        if matches!(self.types.get(package), Type::Package(_) | Type::PackageName(_)) {
            self.unresolved.insert((package, name));
        }
    }

    /// Lists the top-level names (`p.Data`) that references read so far name and no class path
    /// entry defines, sorted.
    pub fn unresolved_names(&self) -> Vec<String> {
        let full = |&(package, name): &(TypeId, NameId)| {
            let package = match *self.types.get(package) {
                Type::Package(p) => self.full_name(p),
                Type::PackageName(n) => self.name(n).to_owned(),
                _ => String::new(),
            };
            match package.is_empty() {
                true => self.name(name).to_owned(),
                false => format!("{package}.{}", self.name(name)),
            }
        };
        let mut names: Vec<String> = self.unresolved.iter().map(full).collect();
        names.sort();
        names
    }

    /// Determines whether a Scala source of the run defines top-level name `full` (`p.Data`).
    pub fn is_defined_by_source(&mut self, full: &str) -> bool {
        let (package, name) = full.rsplit_once('.').unwrap_or(("", full));
        let Some(package) = self.package(package) else { return false };
        let decls = self.decl(package, name).unwrap_or_default();
        decls.into_iter().any(|s| self.symbol(s).kind != Kind::Package && self.is_from_scala_source(s))
    }

    /// Determines whether `s` is defined by a Scala source of the run rather than by a TASTy file,
    /// a class file or a Java source.
    pub fn is_from_scala_source(&mut self, s: SymbolId) -> bool {
        self.symbol(s).tree.is_none() && !self.is_java_defined(s) && !self.is_pickled(s)
    }
}
