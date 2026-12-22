// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! dotty's `checkNoPrivateOverrides`: a private method, lazy value, variable or value not local to
//! `this` may not match a member of a base class, which the JVM would let it override.

use super::super::Typer;
use super::OverrideChecks;
use names::nme;
use syntax::ast::Span;
use syntax::diag::Message;
use tasty::tags::{LAZY, LOCAL, MUTABLE};
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Notes an error for each private method, lazy value, variable or value of `own`, the class's
    /// declarations, that matches a non-private member of a base class under its name or target
    /// name, as `private def p: Int` in `class C extends B` with `def p: Int` in `B`; at the
    /// name of its definition, for `report_refchecks_errors`. A private strict value is checked
    /// only if it is not local, as a `private val` parameter or a value read through another
    /// instance in the class's body.
    pub fn private_overrides(&self, t: &mut Typer<'_>, own: &[SymbolId]) {
        for &d in own {
            let s = t.u.symbol(d);
            let checked =
                s.kind == Kind::Def || [LAZY, MUTABLE].iter().any(|&f| s.flags.has(f)) || !s.flags.has(LOCAL);
            if !s.is_private() || !checked || s.name == nme::CONSTRUCTOR {
                continue;
            }
            let Some(m) = self.matching_base_decl(t, d) else { continue };
            let other = match t.u.symbol(m).owner {
                Some(o) => format!("{} in {}", t.syms.described(t.u, m), t.syms.described(t.u, o)),
                None => t.syms.described(t.u, m),
            };
            let text = format!("private {} cannot override {other}", t.syms.described(t.u, d));
            let tree = t.syms.def_trees.get(&d).copied();
            let at = tree.map_or(self.span, |tree| {
                let point = t.ast.span(tree).point();
                Span::new(point, point, point)
            });
            t.refchecks_error(at, Message { text, id: None });
        }
    }

    /// The first non-private declaration of a base class named as `d`, or else as `d`'s target
    /// name, that matches `d` seen from the class (dotty's `matchingDecl`).
    fn matching_base_decl(&self, t: &mut Typer<'_>, d: SymbolId) -> Option<SymbolId> {
        let (name, target) = (t.u.symbol(d).name.clone(), t.u.symbol(d).run_name().to_string());
        t.complete(d);
        for &b in &self.bases {
            let decls = t.u.symbol(b).decls.clone();
            for wanted in [&name, &target] {
                for &m in &decls {
                    let sm = t.u.symbol(m);
                    if sm.name != *wanted || sm.is_private() || !sm.is_term_member() {
                        continue;
                    }
                    t.complete(m);
                    if t.matches_loosely(self.site, d, m) {
                        return Some(m);
                    }
                }
                if name == target {
                    break;
                }
            }
        }
        None
    }
}
