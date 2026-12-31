use std::hash::{Hash, Hasher};

/// The language a symbol is defined in, whose rules erase its type (dotty's `SourceLanguage`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SourceLanguage {
    Java,
    /// Scala 2 as dotty erases it, a method's type parameter in an intersection by its bound.
    Scala2,
    /// Scala 2 as its class files hold it, such a type parameter as an abstract type: the methods
    /// of a Scala 2 pickle.
    Scala2Pickle,
    Scala3,
}

/// The settings that change what the universe's computations give (dotty's `Mode` and the
/// settings of `ctx`): those of the run, of the file at hand and of the computation in progress.
/// Remembered results hold only under the modes they were computed in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
    /// Whether comparisons capture the wildcards within type arguments.
    pub captures_wildcards: bool,
    /// Whether the right-hand sides of opaque types defined outside TASTy are seen through every
    /// prefix (after dotty's `ElimOpaque`).
    pub opaques_elided: bool,
    /// Whether the right-hand sides of opaque types are seen through the `this` of their owner also
    /// from outside it.
    pub opaques_seen_through_this: bool,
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
    /// The language whose rules `erase` follows: the one of the symbol whose type it erases.
    pub erasure: SourceLanguage,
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
            captures_wildcards: false,
            opaques_elided: false,
            opaques_seen_through_this: false,
            match_type_rules: crate::MatchTypeRules::Spec,
            distributes_and: true,
            keeps_captures: false,
            following_eta_alias: false,
            erasure: SourceLanguage::Scala3,
            pseudo_unions: false,
        }
    }
}

impl Hash for Modes {
    /// Hashes the modes as one word of bits.
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Modes {
            jvm_target,
            tasty_only,
            scala_js,
            javalib_sources,
            compiles_scala_library,
            null_mode: crate::NullMode { explicit, safe },
            checks_bounds_or_self_type,
            captures_wildcards,
            opaques_elided,
            opaques_seen_through_this,
            match_type_rules,
            distributes_and,
            keeps_captures,
            following_eta_alias,
            erasure,
            pseudo_unions,
        } = *self;
        let rules = match match_type_rules {
            crate::MatchTypeRules::Spec => 0,
            crate::MatchTypeRules::Legacy => 1,
            crate::MatchTypeRules::Both => 2,
        };
        let flags = [
            jvm_target,
            tasty_only,
            scala_js,
            javalib_sources,
            compiles_scala_library,
            explicit,
            safe,
            checks_bounds_or_self_type,
            captures_wildcards,
            opaques_elided,
            opaques_seen_through_this,
            distributes_and,
            keeps_captures,
            following_eta_alias,
            erasure == SourceLanguage::Scala2,
            erasure == SourceLanguage::Scala2Pickle,
            erasure == SourceLanguage::Java,
            pseudo_unions,
        ];
        state.write_u32(flags.iter().fold(rules, |bits, &f| bits << 1 | u32::from(f)));
    }
}
