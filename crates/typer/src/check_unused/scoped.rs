// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The `CanEqual` instance a comparison finds in the scopes around it (dotty's
//! `CheckUnused.resolveScoped` for `==` and `!=`).

use super::imports::{Selector, SelectorKind};
use super::{CheckUnused, Scope};
use crate::Typer;
use tasty::tags::GIVEN;
use tasty::{SymbolId, TypeId};

impl CheckUnused {
    /// Marks as used the import selector of the first implicit, in the scopes around comparison
    /// `left == right` from the innermost, whose type conforms to `CanEqual[left, right]`: a
    /// `given` selector of its import, or one naming it; none if a class around it has one first.
    pub fn resolve_can_equal(&mut self, typer: &mut Typer, left: TypeId, right: TypeId) {
        let (left, right) = (typer.u.widen(left), typer.u.widen(right));
        let Some(pt) = typer.can_equal_type(left, right) else { return };
        for i in (0..self.scopes.len()).rev() {
            match self.scopes[i] {
                Scope::Owner(c) if typer.u.is_class(c) => {
                    let members = typer.implicits_of_this(c);
                    if let Some(m) = members.into_iter().find(|&m| conforms(typer, m, pt)) {
                        self.ref_usage(typer, m);
                        return;
                    }
                }
                Scope::Owner(_) => {}
                Scope::Import(k) => {
                    if self.mark_imported_can_equal(typer, k, pt) {
                        return;
                    }
                }
            }
        }
    }

    /// Marks the selector of import `k` that imports its first implicit conforming to `pt`; whether
    /// it imports one.
    fn mark_imported_can_equal(&mut self, typer: &mut Typer, k: usize, pt: TypeId) -> bool {
        let qual = self.imports[k].qual;
        let selectors = self.imports[k].selectors.clone();
        for m in typer.implicits_of_path(qual) {
            let name = typer.u.symbol(m).name.clone();
            let given = typer.u.symbol(m).flags.has(GIVEN);
            let renamed = selectors.iter().any(|s| s.name == name && s.rename != name);
            let visible = selectors.iter().any(|s| match s.kind {
                SelectorKind::Named => s.name == name,
                SelectorKind::Wildcard { given: true } => given,
                SelectorKind::Wildcard { given: false } => !given && !renamed,
                SelectorKind::Unimport => false,
            });
            if !visible || !conforms(typer, m, pt) {
                continue;
            }
            let marks = |s: &&Selector| match s.kind {
                SelectorKind::Wildcard { given } => given,
                SelectorKind::Named => s.name == name,
                SelectorKind::Unimport => false,
            };
            let found = selectors.iter().find(marks);
            if let Some(s) = found {
                self.use_selector(s.span);
            }
            self.ref_usage(typer, m);
            return true;
        }
        false
    }
}

/// Whether the type of implicit `m`, a value's, conforms to `pt`.
fn conforms(typer: &mut Typer, m: SymbolId, pt: TypeId) -> bool {
    let info = typer.u.info(m);
    let widened = typer.u.widen(info);
    typer.u.is_subtype(widened, pt)
}
