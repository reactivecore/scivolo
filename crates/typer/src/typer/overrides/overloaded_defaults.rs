// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! Overloaded methods of a class of which several have default arguments, inherited ones included.

use super::super::Typer;
use super::{OverrideChecks, overridable};
use crate::namer::private_leaks::located;
use names::name_kinds;
use rustc_hash::FxHashMap;
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Reports each method name of which the class has two alternatives with default arguments, as
    /// `o` of `trait A { def o(x: List[Int] = Nil) = 1 }; trait B { def o(x: List[String] = Nil) =
    /// "" }; class C extends A, B`, whose default getters would override each other (dotty's
    /// `checkOverloadedRestrictions`); noted for `report_refchecks_errors`.
    pub fn overloaded_defaults(&self, t: &mut Typer<'_>) {
        for name in self.names_with_defaults(t) {
            let alternatives = self.alternatives(t, &name);
            let with_defaults: Vec<SymbolId> =
                alternatives.into_iter().filter(|&m| t.has_defaults(m)).collect();
            let [first, _, ..] = with_defaults[..] else { continue };
            let (class, method) = (t.syms.described(t.u, self.cls), t.syms.described(t.u, first));
            let owners = with_defaults.iter().filter_map(|&m| t.u.symbol(m).owner).collect::<Vec<_>>();
            let owners = owners.into_iter().map(|o| located(t, o)).collect::<Vec<_>>().join(" and ");
            t.refchecks_error(
                self.span,
                format!(
                    "in {class}, multiple overloaded alternatives of {method} define default arguments.\nThe members with defaults are defined in {owners}."
                ),
            );
        }
    }

    /// Lists the names of the methods of which two classes among the class and its base classes
    /// declare a default getter.
    fn names_with_defaults(&self, t: &Typer<'_>) -> Vec<String> {
        let mut first_owners: FxHashMap<&str, SymbolId> = FxHashMap::default();
        let mut names: Vec<String> = Vec::new();
        for &c in std::iter::once(&self.cls).chain(&self.bases) {
            for &d in &t.u.symbol(c).decls {
                let Some((name, _)) = t.u.symbol(d).name.split_once(name_kinds::DEFAULT_GETTER) else {
                    continue;
                };
                if *first_owners.entry(name).or_insert(c) != c && !names.iter().any(|n| n == name) {
                    names.push(name.to_owned());
                }
            }
        }
        names
    }

    /// Lists the methods `name` of the class, declared or inherited and not overridden.
    fn alternatives(&self, t: &mut Typer<'_>, name: &str) -> Vec<SymbolId> {
        let mut named = t.u.decls_named(self.cls, name).to_vec();
        named.extend(self.bases.iter().flat_map(|&b| overridable(t.u, b, name)));
        named.retain(|&m| t.u.symbol(m).kind == Kind::Def);
        named.iter().for_each(|&m| t.complete(m));
        named.sort_by_key(|&m| !t.is_concrete(m));

        let mut found: Vec<SymbolId> = Vec::new();
        for m in named {
            if !found.iter().any(|&f| t.same_member(self.site, f, m) && self.types_match(t, f, m)) {
                found.push(m);
            }
        }
        found
    }
}
