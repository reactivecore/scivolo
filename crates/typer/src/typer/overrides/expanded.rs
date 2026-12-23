use super::{OverrideChecks, Typer};
use syntax::ast::Span;
use tasty::SymbolId;

impl Typer<'_> {
    /// Checks each of `classes`, defined by the inline expansion at `span`, as `check_expanded_class`
    /// does; reports its errors at once if `checked`, for the code of `typeChecks`, as dotty runs
    /// `RefChecks` on that code.
    pub fn check_expanded_classes(&mut self, classes: &[SymbolId], span: Span, checked: bool) {
        let noted = self.deferred_marks();
        classes.iter().for_each(|&c| self.check_expanded_class(c, span));
        if checked {
            self.report_checks_since(noted);
        }
    }

    /// Notes errors at `span`, for the reports after typing, or refuses class `cls`, defined by the
    /// inline expansion at `span`, if dotty's `RefChecks` or `ElimErasedValueType` reject it, as
    /// they check the classes of expansions: for `new Fin { def f(x: V) = "V" }` of an inline
    /// method with `V` bound to `Int`, a member that then overrides final `def f(x: Int)` of `Fin`
    /// (E164), or two members that then clash after erasure (E120). The members copied from source
    /// code are checked with the modifiers of their originals, those of macro results with their
    /// TASTy modifiers. The double definitions and unimplemented members are left to the checks of
    /// the class where it was written: binding a type parameter makes no two members differ that
    /// matched before.
    fn check_expanded_class(&mut self, cls: SymbolId, span: Span) {
        let site = crate::defn::type_ref(self.u, cls);
        let bases = self.u.linearization(cls).into_iter().skip(1).collect();
        let own = self.u.symbol(cls).decls.clone();
        let lent = self.lend_flags(&own);
        let waiting = self.waiting_overrides.val_params.len();
        OverrideChecks { cls, span, site, bases }.refchecks(self, own);
        self.check_val_parameter_overrides(waiting);
        lent.iter().for_each(|s| _ = self.syms.flags.remove(s));
    }

    /// Gives each of `members` without source modifiers those of the symbol it was copied from,
    /// else those its TASTy modifiers stand for, returning the members given them.
    fn lend_flags(&mut self, members: &[SymbolId]) -> Vec<SymbolId> {
        let mut lent = Vec::new();
        for &m in members {
            if self.syms.flags.contains_key(&m) {
                continue;
            }
            let mut original = m;
            while let Some(&o) = self.syms.copy_origins.get(&original) {
                original = o;
                if self.syms.flags.contains_key(&o) {
                    break;
                }
            }
            let flags = match self.syms.flags.get(&original) {
                Some(&flags) => flags,
                None => crate::symbols::unpickled(self.u, m),
            };
            self.syms.flags.insert(m, flags);
            lent.push(m);
        }
        lent
    }
}
