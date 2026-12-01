// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
use super::Typer;
use super::find_ref::Name;
use crate::ctx::{Level, LevelId};
use crate::symbols::Completion;
use syntax::ast::Span;
use tasty::SymbolId;

/// The classes whose members a package object does not contribute (dotty's `topClasses`).
const TOP_CLASSES: [&str; 4] = ["scala.Any", "scala.Matchable", "java.lang.Object", "scala.AnyVal"];

impl Typer<'_> {
    /// The members named `name` of package `p`: its own and those of its package objects, the
    /// ones the unit defines among them completed first; of package `scala` its own types or
    /// terms if it has some (dotty's `computeMembersNamed`).
    pub fn package_members(&mut self, p: SymbolId, name: &str) -> Vec<SymbolId> {
        self.complete_package_objects(p);
        let mut members = self.u.decls_named(p, name);
        members.retain(|&m| !self.jdk_lacks(m));
        let scala = p == self.defn.scala;
        let own: Vec<bool> = members.iter().map(|&m| self.u.is_type_symbol(m)).collect();
        if scala && own.contains(&true) && own.contains(&false) {
            return members;
        }
        let Ok(objects) = self.u.package_objects(p) else {
            self.unsupported_at(Span::NONE, "package object that cannot be read");
            return members;
        };
        for o in objects {
            for m in self.class_members(o, name) {
                let shadowed = scala && own.contains(&self.u.is_type_symbol(m));
                if !shadowed && !members.contains(&m) && self.is_package_object_member(o, m) {
                    members.push(m);
                }
            }
        }
        members
    }

    /// Whether package member `m` is a `java.*` class or object of the library that the JDK of
    /// the release lacks, as JDK 17 lacks `java.util.SequencedCollection` (dotty does not find it).
    fn jdk_lacks(&mut self, m: SymbolId) -> bool {
        let class = match self.u.is_module(m) {
            true => self.u.module_class(m),
            false => Some(m),
        };
        class.is_some_and(|c| self.u.jdk_lacks_class(c))
    }

    /// Completes the package objects the unit defines in package `p`, in declaration order.
    fn complete_package_objects(&mut self, p: SymbolId) {
        let pending = |t: &Self, o| matches!(t.syms.completions.get(&o), Some(Completion::Pending { .. }));
        let defs = self.syms.package_object_defs.get(&p).into_iter().flatten();
        if !defs.into_iter().any(|&o| pending(self, o)) {
            return;
        }
        let decls = self.u.symbol(p).decls.iter().copied();
        let named: Vec<SymbolId> =
            decls.filter(|&d| pending(self, d) && self.is_named_package_object(d)).collect();
        for o in named {
            if pending(self, o) {
                self.complete(o);
            }
        }
    }

    /// Returns the level outside `l` if `l` holds the members of a package object that a lookup
    /// of `name` skips: always for a term, for a type unless the object defines opaque types
    /// (dotty's `isTransparentPackageObject`); else `l`. A bare `getClass` in a top-level
    /// definition thus refers to `Predef.getClass`, not to the package object's.
    pub fn past_package_object(&self, l: LevelId, name: Name) -> LevelId {
        let Level::Members(o) = *self.levels.get(l) else { return l };
        let opaque = self.u.symbol(o).flags.has(tasty::tags::OPAQUE);
        let transparent = self.is_named_package_object(o) && (!name.is_type || !opaque);
        self.levels.outer(l).filter(|_| transparent).unwrap_or(l)
    }

    /// Whether member `m` of package object `o` is one its package has: not private, and not
    /// one of a top class.
    fn is_package_object_member(&mut self, o: SymbolId, m: SymbolId) -> bool {
        let owner = self.u.symbol(m).owner;
        let top = owner.is_some_and(|c| TOP_CLASSES.contains(&self.u.full_name(c).as_str()));
        let private = self.u.symbol(m).flags.has(tasty::tags::PRIVATE) && owner != Some(o);
        !top && !private
    }
}
