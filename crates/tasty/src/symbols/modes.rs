/// The settings that change what the universe's computations give (dotty's `Mode` and the
/// settings of `ctx`): those of the run, of the file at hand and of the computation in progress.
/// Remembered results hold only under the modes they were computed in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Modes {
    /// Whether the compilation targets the JVM.
    pub jvm_target: bool,
    /// Whether only the TASTy of the sources is written.
    pub tasty_only: bool,
    /// Whether the sources are compiled for Scala.js (dotty's `-scalajs`).
    pub scala_js: bool,
    /// Whether the sources compiled are javalib's, whose TASTy classes are then Scala classes.
    pub javalib_sources: bool,
    /// Whether the sources are Scala's library.
    pub compiles_scala_library: bool,
    /// How comparisons treat `Null`.
    pub null_mode: crate::NullMode,
    /// Whether comparisons check a type argument's bounds or a self type.
    pub checks_bounds_or_self_type: bool,
    /// Whether the right-hand sides of opaque types defined outside TASTy are seen through every
    /// prefix (after dotty's `ElimOpaque`).
    pub opaques_elided: bool,
    /// How the cases of match types are matched, by the source version of the code at hand.
    pub match_type_rules: crate::MatchTypeRules,
    /// Whether an intersection of two applications of one constructor merges their arguments, by
    /// the source version of the code at hand (dotty's `enablesDistributeAnd`).
    pub distributes_and: bool,
    /// Whether normalized types keep capture-checking annotations: in a capture-checked file
    /// (ADR 0126).
    pub keeps_captures: bool,
    /// Whether `map_type` is dealiasing a type constructor to see if it is an eta-expansion.
    pub following_eta_alias: bool,
    /// Whether `erase` erases as Scala 2 does, for the signature of a Scala 2 symbol.
    pub scala2_erasure: bool,
    /// Whether `erase` erases a union to Scala.js's pseudo-union, for the type of a Scala 2
    /// symbol rather than a signature (dotty's `isSymbol && sourceLanguage.isScala2`).
    pub pseudo_unions: bool,
}

impl Default for Modes {
    fn default() -> Self {
        Modes {
            jvm_target: false,
            tasty_only: false,
            scala_js: false,
            javalib_sources: false,
            compiles_scala_library: false,
            null_mode: Default::default(),
            checks_bounds_or_self_type: false,
            opaques_elided: false,
            match_type_rules: crate::MatchTypeRules::Spec,
            distributes_and: true,
            keeps_captures: false,
            following_eta_alias: false,
            scala2_erasure: false,
            pseudo_unions: false,
        }
    }
}
