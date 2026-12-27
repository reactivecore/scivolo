// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//! The classpath members a unit's definitions replace.

use super::toplevel_conflicts::NO_CONSTRUCTOR_PROXY;
use crate::tpd::TNodeId;
use crate::typer::Typer;
use syntax::ast::flags::FlagSet;
use tasty::{Kind, SymbolId};

/// The well-known symbols the definitions of a unit replace.
#[derive(Default)]
pub struct ReplacedWellKnown {
    /// Those not yet defined.
    pending: Vec<SymbolId>,
    /// Those replaced.
    done: Vec<SymbolId>,
}

impl ReplacedWellKnown {
    /// Whether a removed well-known symbol waits for the unit's definition that replaces it.
    pub fn is_waiting(&self) -> bool {
        !self.pending.is_empty()
    }
}

impl Typer<'_> {
    /// Removes the TASTy members, the Scala library's Java classes and the stand-ins of package
    /// `package` that a unit's member `name` replaces: those of that name and of its companion's
    /// (dotty's `isDefinedInCurrentRun`), not the JDK classes a name Scala Native gives them
    /// stands for; of a package object's members only one of that name that is a type if `kind`,
    /// the unit's member's, is one, so `type STM` stays beside the unit's `object STM`, and the
    /// term if a class of `flags` has a constructor proxy (`C(1)` for `class C(i: Int)`). Keeps
    /// the removed well-known symbols for `replace_well_known`.
    pub fn unenter_classpath_members(&mut self, package: SymbolId, name: &str, kind: Kind, flags: FlagSet) {
        let has_proxy = kind == Kind::Class && !flags.is_one_of(NO_CONSTRUCTOR_PROXY);
        let base = name.strip_suffix('$').unwrap_or(name);
        let names = [base.to_owned(), format!("{base}$")];
        let found = names.each_ref().map(|n| self.u.decls_named(package, n));
        for (n, d) in names.iter().zip(found).flat_map(|(n, ds)| ds.into_iter().map(move |d| (n, d))) {
            let outside = self.u.symbol(d).tree.is_some() || self.u.is_stand_in(d);
            let own = self.u.symbol(d).owner == Some(package);
            let is_type = self.u.is_type_symbol(d);
            let replaced = own || *n == name && (is_type == kind.is_type() || !is_type && has_proxy);
            if replaced && (outside || self.u.is_library_java_stub(d)) && self.u.symbol(d).name == *n {
                if self.defn.is_well_known(d) || self.u.defn().is_well_known(d) {
                    self.replaced.pending.push(d);
                }
                self.u.unenter(d);
            }
        }
    }

    /// Makes unit definition `sym` the well-known symbol it replaces, if any: in `Defn`, the
    /// universe's and the root imports, as dotty's `Definitions` resolve to the definitions of
    /// the run that compiles the library.
    pub fn replace_well_known(&mut self, sym: SymbolId) {
        let s = self.u.symbol(sym);
        let (name, kind, owner) = (&s.name, s.kind, s.owner);
        let same = |u: &tasty::Universe, d: SymbolId| {
            let d = u.symbol(d);
            d.name == *name && d.kind == kind && d.owner == owner
        };
        let Some(i) = self.replaced.pending.iter().position(|&d| same(self.u, d)) else { return };
        let old = self.replaced.pending.swap_remove(i);
        self.defn.replace(old, sym);
        self.u.replace_defn(old, sym);
        self.replaced.done.push(old);
        self.replace_root_imports(old, sym);
    }

    /// Refuses each typed tree that still refers to a well-known symbol the unit removed, replaced
    /// or not, or has it as its type's class.
    pub fn check_well_known_uses(&mut self) {
        let mut replaced = std::mem::take(&mut self.replaced.done);
        replaced.append(&mut self.replaced.pending);
        if replaced.is_empty() {
            return;
        }
        for node in (0..self.tpd.len()).map(TNodeId::new) {
            let class = self.tpd.get(node).tpe.and_then(|t| self.u.class_symbol(t));
            let sym = self.tpd.sym(node);
            if replaced.iter().any(|&old| sym == Some(old) || class == Some(old)) {
                let span = self.tpd.span(node);
                self.unsupported_at(
                    span,
                    "a reference to a library symbol a definition of the unit replaces",
                );
            }
        }
    }
}
