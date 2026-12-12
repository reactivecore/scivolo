use super::{Refusal, Typer};

/// The refusal of a match type whose reduction exceeded the reduction budget.
const REDUCTIONS_EXHAUSTED: &str = "match type reduction over the reduction budget";

impl Typer<'_> {
    /// Takes the budgets typing exhausted, as the refusals they cause: match type reductions,
    /// alias, subtype and type lambda application depths, type variable bound propagation if `bounds`, and arrays of
    /// themselves.
    pub fn take_exhausted_budgets(&mut self, bounds: bool) -> Vec<Refusal> {
        let u = &mut self.u.budgets;
        let budgets = [
            (std::mem::take(&mut u.reductions_exhausted), REDUCTIONS_EXHAUSTED),
            (std::mem::take(&mut u.aliases_exhausted), tasty::ALIASES_TOO_DEEP),
            (std::mem::take(&mut u.subtypes_exhausted), tasty::SUBTYPES_TOO_DEEP),
            (std::mem::take(&mut u.betas_exhausted), tasty::BETAS_TOO_DEEP),
            (bounds && self.constraint.take_exhausted(), crate::constraint::CHECKS_TOO_DEEP),
            (std::mem::take(&mut u.erasure_exhausted), tasty::ARRAY_OF_ITSELF),
        ];
        budgets
            .into_iter()
            .filter_map(|(exhausted, refusal)| exhausted.then_some(Refusal::gap(refusal)))
            .collect()
    }

    /// Tells whether typing exhausted a budget `take_exhausted_budgets` takes.
    pub fn budget_exhausted(&self) -> bool {
        let u = &self.u.budgets;
        u.reductions_exhausted
            || u.aliases_exhausted
            || u.subtypes_exhausted
            || u.betas_exhausted
            || u.erasure_exhausted
            || self.constraint.is_exhausted()
    }
}
