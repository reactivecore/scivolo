/// The refusal of a unit with a type lambda application left unreduced (`betas_exhausted`).
pub const BETAS_TOO_DEEP: &str = "type lambda applications nested over their depth budget";

/// The counters and refusals of a universe's bounded computations: comparisons, match type
/// reductions, alias following, erasure of arrays, base types and opaque lifts.
#[derive(Clone, Copy, Default)]
pub struct Budgets {
    /// How many steps comparisons have taken computing atoms and `Nothing`-ness.
    pub subtype_steps: u64,
    /// How many more reductions the outermost reduction in progress may start.
    pub reductions_left: u32,
    /// Whether a reduction was refused: over a budget, or reaching its own match type again.
    pub reductions_exhausted: bool,
    /// How many `referenced_alias` calls are in progress.
    pub alias_depth: u32,
    /// Whether `referenced_alias` refused to follow an alias, too deep inside others.
    pub aliases_exhausted: bool,
    /// Whether a comparison gave up nested deeper than `subtype::MAX_DEPTH`.
    pub subtypes_exhausted: bool,
    /// How many `beta_reduced` calls are in progress, one inside another.
    pub beta_depth: u32,
    /// Whether `beta_reduced` left an application unreduced, too deep inside others.
    pub betas_exhausted: bool,
    /// Whether `overriding_bounds` is meeting upper bounds by `glb`; a meet inside it builds
    /// the intersection without comparing.
    pub meeting_bounds: bool,
    /// How many array types `erase` is inside of.
    pub erased_array_depth: u32,
    /// Whether `erase` met an array type of itself.
    pub erasure_exhausted: bool,
    /// How many base type computations were cut short: by the same merge in progress or by
    /// `base_types::MAX_DEPTH`.
    pub base_type_cuts: u64,
    /// How many type member infos were taken without their refinement, or met with it without
    /// comparing, the refinement's lookup or meet needing the same member of the same prefix
    /// again, or the meet nested in `member_info::PENDING_MEET_THRESHOLD` others.
    pub refinement_cuts: u64,
    /// How many references were left unresolved, inside `resolve::MAX_RESOLVING` other resolutions
    /// or for a type bounded by itself.
    pub resolution_cuts: u64,
    /// How many type bounds meets the outermost one in progress started inside it.
    pub nested_meets: u32,
    /// How many comparisons succeeded through a reference lifted to an object's `this`.
    pub opaque_lifts: u64,
}

impl Budgets {
    /// How many reductions an outermost reduction starts at most, over all comparisons.
    pub const MAX_TOTAL_REDUCTIONS: u32 = 100_000;
    /// How many `referenced_alias` calls may be in progress, one inside another through the
    /// aliases they follow, as `B = a.T` with `a: A` and `A = b.T` with `b: B`.
    pub const MAX_NESTED_ALIASES: u32 = 64;
    /// How many `beta_reduced` calls may be in progress, one inside another through the
    /// applications their results reduce, as `L[L]` with `type L[F[_[_]]] = F[F]`.
    pub const MAX_NESTED_BETA: u32 = 64;
    /// The most dimensions an array type of the JVM has.
    pub const MAX_ARRAY_DIMENSIONS: u32 = 255;

    /// Tells whether a reduction, an alias or a comparison was refused since its flag was last
    /// cleared, so that a result found meanwhile may be wrong and is not remembered.
    pub fn refused(&self) -> bool {
        self.reductions_exhausted || self.aliases_exhausted || self.subtypes_exhausted || self.betas_exhausted
    }

    /// Sets the refusals back to those of `before`, after computations whose results a program
    /// does not depend on, as those of a warning.
    pub fn restore_refusals(&mut self, before: &Budgets) {
        self.reductions_exhausted = before.reductions_exhausted;
        self.aliases_exhausted = before.aliases_exhausted;
        self.subtypes_exhausted = before.subtypes_exhausted;
        self.betas_exhausted = before.betas_exhausted;
    }

    /// Clears the refusals and the alias depth before a compilation unit is typed.
    pub fn clear_refusals(&mut self) {
        self.reductions_exhausted = false;
        self.erasure_exhausted = false;
        self.alias_depth = 0;
        self.aliases_exhausted = false;
        self.subtypes_exhausted = false;
        self.betas_exhausted = false;
    }
}
