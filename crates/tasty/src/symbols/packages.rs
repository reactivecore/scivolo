//! Package symbols, the packages paths and qualified names refer to, and the package table: each
//! TASTy file of a library with the package and name it is entered under, kept in the library
//! image so that opening a universe reads no other file name.

use super::jdk_declarations::JDK_DECLARATIONS;
use super::{Flags, Kind, Symbol, SymbolId, Universe, jdk};
use crate::types::{NameId, Type, TypeId};
use names::nme;

impl Universe {
    /// The package of qualified name `name`, entered with its enclosing packages if new; `""`
    /// and `<empty>`, the package of files at the root of a jar, are the root.
    pub fn enter_package(&mut self, name: &str) -> SymbolId {
        let name = if name == nme::EMPTY_PACKAGE { "" } else { name };
        if let Some(&p) = self.packages.get(name) {
            return p;
        }
        let (outer, simple) = name.rsplit_once('.').unwrap_or(("", name));
        let owner = self.enter_package(outer);
        let id = self.define(Symbol {
            name: simple.to_owned(),
            kind: Kind::Package,
            owner: Some(owner),
            flags: Flags::default(),
            target: None,
            is_extern: false,
            name_kind: crate::NameKind::Simple,
            decls: Vec::new(),
            tree: None,
        });
        self.packages.insert(name.to_owned(), id);
        id
    }

    /// Determines the package `t` refers to: a package, the path `_root_`, or a path selecting an
    /// entered package from its owner or the owner's `this`, as TASTy refers to
    /// `scala.collection`.
    pub fn package_of(&self, t: TypeId) -> Option<SymbolId> {
        match *self.types.get(t) {
            Type::Package(p) => Some(p),
            Type::TermRef(prefix, name) if self.is_root_path(prefix, name) => Some(self.root()),
            Type::TermRef(prefix, name) => {
                let owner = match *self.types.get(prefix) {
                    Type::This(o) => self.package_of(o)?,
                    _ => self.package_of(prefix)?,
                };
                let name = self.name(name);
                match owner == self.root() {
                    true => self.package(name),
                    false => self.package(&format!("{}.{name}", self.full_name(owner))),
                }
            }
            _ => None,
        }
    }

    /// Determines whether term `name` of `prefix` is the path `_root_` as written in source
    /// (dotty's `RootPackage`).
    pub fn is_root_path(&self, prefix: TypeId, name: NameId) -> bool {
        *self.types.get(prefix) == Type::NoPrefix && self.name(name) == nme::ROOT_PKG
    }

    /// Determines the package of qualified name `name`, a JDK package not entered yet entered with
    /// its enclosing packages, as `java.time` read by name from TASTy.
    pub fn package_or_jdk(&mut self, name: NameId) -> Option<SymbolId> {
        let full = self.name(name).to_owned();
        if let Some(p) = self.package(&full) {
            return Some(p);
        }
        let mut owner = self.package("")?;
        for part in full.split('.') {
            let part = self.intern_name(part);
            let entered = self.jdk_decl(owner, part);
            owner = entered.into_iter().find(|&s| self.symbol(s).kind == Kind::Package)?;
        }
        Some(owner)
    }
}

/// The name of the package table in a library image.
pub const PACKAGE_TABLE: &str = "scivolo/tasty-packages";

/// The format of the package table.
const FORMAT: u32 = 2;

/// What the package table depends on besides the file names: its format and the JDK renames.
pub fn package_table_version() -> String {
    format!("{FORMAT} {:?}", jdk::RENAMED)
}

/// The package table of the `.tasty` files among `names` but the JDK's declarations: a line
/// `package\tname\tpath` per file, in the order of the paths; Scala Native's renamed JDK classes
/// under their JDK names.
pub fn package_table(names: &[&str]) -> String {
    let in_packages = |n: &&str| n.ends_with(".tasty") && !n.starts_with(JDK_DECLARATIONS);
    let mut paths: Vec<&str> = names.iter().copied().filter(in_packages).collect();
    paths.sort_unstable();
    let mut out = String::new();
    for path in paths {
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
        let (dir, stem) = (dir.replace('/', "."), file.strip_suffix(".tasty").unwrap_or(file));
        let (dir, stem) = match jdk::jdk_name(&dir, stem) {
            Some((pkg, name)) => (pkg.to_owned(), name),
            None => (dir, stem.to_owned()),
        };
        out.extend([dir.as_str(), "\t", &stem, "\t", path, "\n"]);
    }
    out
}
