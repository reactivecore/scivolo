// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymbolLoaders.scala
//! The package members dotty has without a definition: the companions its package loader enters
//! for class files, and the constructor proxies of the classes of package objects.

use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::SymbolId;
use tasty::tags::EXPORTED;

/// The refusal of a package member that dotty's package loader enters for a file of the class
/// path without a definition, as the object of a trait without a companion.
pub const ABSENT: Refusal =
    Refusal::gap("a package member dotty enters for a class file without a definition");

/// The refusal of the method dotty enters for the constructor proxy of a class a package object
/// exports.
const EXPORTED_PROXY: Refusal =
    Refusal::gap("the constructor proxy forwarder of a class a package object exports");

impl Host {
    /// Finds what dotty's package loader has for name `name` of package `pkg`, which declares
    /// `all` of that name but none of the kind asked: the constructor proxy object of a class
    /// `name` that gets one. Refuses the object of another class `name`, the object class `C$` of
    /// a class `C` without an object, and the class of an object `name`, which dotty enters
    /// for the files of the class path without a definition; see `nested_class_file` for the
    /// names of none.
    pub fn loader_companion(
        &mut self,
        pkg: SymbolId,
        all: &[SymbolId],
        name: &str,
        is_type: bool,
    ) -> Fallible<Vec<SymbolId>> {
        if all.is_empty() {
            self.nested_class_file(pkg, name)?;
        }
        let is_class = |u: &tasty::Universe, d: SymbolId| u.is_class(d) && !u.is_module_class(d);
        if !is_type {
            let Some(&class) = all.iter().find(|&&d| is_class(&self.u, d)) else { return Ok(Vec::new()) };
            return self.reflect().constructor_proxy(class).map(|m| vec![m]).ok_or(ABSENT);
        }
        let absent = match name.strip_suffix('$') {
            Some(c) => self.u.decls_named(pkg, c).into_iter().any(|d| is_class(&self.u, d)),
            None => all.iter().any(|&d| self.u.is_module(d)),
        };
        if absent { Err(ABSENT) } else { Ok(Vec::new()) }
    }

    /// Refuses name `name` of package `pkg` if it may name the file of a nested class,
    /// `Outer$Inner` with an `Outer` of `pkg`, which dotty's package loader enters as a class and
    /// object of the package.
    fn nested_class_file(&mut self, pkg: SymbolId, name: &str) -> Fallible<()> {
        let outer = name.trim_end_matches('$').split_once('$').map(|(outer, _)| outer);
        match outer.is_some_and(|o| !o.is_empty() && !self.u.decls_named(pkg, o).is_empty()) {
            true => Err(ABSENT),
            false => Ok(()),
        }
    }

    /// Whether `d` is a `java.*` class or object of the library that the JDK of the release
    /// lacks, which dotty does not find.
    pub fn jdk_lacks(&mut self, d: SymbolId) -> bool {
        let class = if self.u.is_module(d) { self.u.module_class(d) } else { Some(d) };
        class.is_some_and(|c| self.u.jdk_lacks_class(c))
    }

    /// Finds the constructor proxy objects of the classes named `name` among `types`, the type
    /// members of the package objects of a package, which dotty enters beside them.
    pub fn package_object_proxies(&mut self, types: &[SymbolId]) -> Vec<SymbolId> {
        let classes = types.iter().filter(|&&t| self.u.is_class(t) && !self.u.is_module_class(t));
        let classes: Vec<SymbolId> = classes.copied().collect();
        classes.into_iter().filter_map(|c| self.reflect().constructor_proxy(c)).collect()
    }

    /// Refuses `methodMember(name)` of a package whose package objects export a type `name`, one
    /// of `types`: for a class dotty enters the forwarder of its constructor proxy too.
    pub fn exported_class_proxy(&self, types: &[SymbolId]) -> Fallible<()> {
        match types.iter().any(|&t| self.u.symbol(t).flags.has(EXPORTED)) {
            true => Err(EXPORTED_PROXY),
            false => Ok(()),
        }
    }
}
