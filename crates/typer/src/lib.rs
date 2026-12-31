//! A typer for Scala 3 scripts: a port of dotty's typing algorithms for the scripting subset,
//! over `syntax` trees, with symbols and types in `tasty::Universe`.
#![allow(non_upper_case_globals)]

mod case_members;
mod check_unused;
mod completion;
pub mod constant_paths;
mod constraint;
mod ctx;
mod defn;
pub mod dump;
mod finish;
pub mod inlining;
mod kept_files;
mod main_proxies;
mod namer;
mod one_unit;
mod package_object_selects;
mod package_paths;
pub mod pickle;
mod pickle_files;
pub mod protected_access;
pub mod sbt;
pub mod sealed;
pub mod semanticdb;
mod signatures;
mod source_units;
mod special;
pub mod stubbed_bodies;
mod suspended_files;
mod suspended_readers;
mod symbols;
mod synthetic_members;
pub mod timings;
pub mod timings_json;
pub mod tpd;
mod typer;
pub mod unpickle;
mod unpickled_units;
pub mod workers;

use crate::inlining::Macros;
use syntax::ast::{Ast, NodeId, Span};
use syntax::diag::Diagnostics;
use syntax::names::{FreshNames, Names};
use syntax::source::SourceFile;
use tasty::Universe;
use tpd::{TNodeId, Tpd};

pub use completion::Request;
pub use defn::selected_package_object;
pub use source_units::SourceUnit;
pub use synthetic_members::SyntheticMembers;
pub use typer::effective_constructors::effective_constructor_info;
pub use typer::source_files::SourceFiles;
pub use typer::type_apply::instantiate_poly;
pub use typer::type_prefix::unstable_type_witness;
pub use typer::unique_names::MetUniques;
pub use typer::widening::widens_to;
pub use typer::{
    RETAINED_BODY, Recorded, Refusal, RefusalKind, Typer, approx, fold_binop, fold_unop, fully_simplified,
    match_type_rules,
};

/// Why a unit is not typed.
pub enum Fallback {
    /// A construct outside the scripting subset, with the kind of its refusal.
    Unsupported { at: Span, what: String, kind: RefusalKind },
    /// Type errors, with the diagnostics.
    Errors(Diagnostics),
}

impl From<Recorded> for Fallback {
    fn from(r: Recorded) -> Self {
        Fallback::Unsupported { at: r.at, what: r.text, kind: r.kind }
    }
}

/// A typed unit: its trees, warnings, and the TASTy of its top-level classes and their
/// dependencies for sbt if asked for.
pub struct Typed {
    pub tpd: Tpd,
    pub root: TNodeId,
    pub diags: Diagnostics,
    pub pickles: Vec<pickle::Pickled>,
    pub dependencies: sbt::Dependencies,
    /// The SemanticDB occurrences of each source file if `Units::semanticdb` asked for them.
    pub semanticdb: Vec<semanticdb::Occurrences>,
    /// The first refusal of a check dotty makes after `PrepJSInterop`, if `Units::late_refusals`
    /// let it wait: the unit is refused unless `PrepJSInterop` reports errors.
    pub late_refusal: Option<(Span, String)>,
    /// Where and why files of the unit were suspended, if `Units::keeps_suspended` let the others
    /// compile without them. `root` still holds the trees of those the others may refer to, their
    /// macro calls unexpanded, so that the lowering learns what it makes of their classes.
    pub suspended: Vec<Recorded>,
    /// The TASTy of the top-level classes of the suspended files that could be pickled, which
    /// declares them to a macro runner that lowers TASTy before they compile.
    pub outlines: Vec<pickle::Pickled>,
}

/// Types the desugared unit `root` of `ast`, parsed with options `cfg`, defining its symbols in
/// `u`, and expands its inline calls, its macro calls through `macros`; `fresh` holds the
/// counters of the unit's fresh names.
pub fn type_unit(
    u: &mut Universe,
    ast: &mut Ast,
    (names, fresh): (&mut Names, &mut FreshNames),
    (root, cfg): (NodeId, syntax::config::Config),
    macros: Option<&mut dyn Macros>,
) -> Result<Typed, Fallback> {
    <Units>::default().type_unit(u, ast, (names, fresh), (root, cfg), macros)
}

/// The typer's knowledge of the script symbols of the units typed so far into one universe.
#[derive(Default)]
pub struct Units<S = ()> {
    syms: symbols::Syms,
    errors_first: bool,
    /// Whether typing stops before the inline calls expand (dotty's `-Ystop-after:typer`).
    typer_only: bool,
    /// Whether the checks of the phases after dotty's `inlining` are left out
    /// (`-Ystop-after:inlining`): deprecations, experimental definitions, looping implicits, the
    /// pattern matcher's warnings.
    pub stops_after_inlining: bool,
    /// The paths of the next unit's source files, relative to the source root.
    pub source_names: Vec<String>,
    pub synthetic_members: S,
    /// The next unit's source files, each at its offset among the sources, if known.
    pub sources: Vec<(SourceFile, syntax::source::Offset)>,
    /// Whether the TASTy of the next unit's top-level classes is pickled before its inline calls
    /// expand.
    pub pickles_tasty: bool,
    /// If set, where and why pickling a file's classes was refused: such a file keeps its other
    /// output, without its TASTy.
    pub unpickled: Option<Vec<(Span, String)>>,
    /// Whether the dependencies sbt's Zinc reads of the next unit's classes are extracted.
    pub zinc_dependencies: bool,
    /// Whether the SemanticDB occurrences of the next unit's source files are extracted.
    pub semanticdb: bool,
    /// The group of the next unit's files this process compiles; the other files' bodies are
    /// left out (`stubbed_bodies`).
    pub file_group: Option<syntax::config::FileGroup>,
    /// How the processes of the run agree on the numbers of `$N$` names.
    pub names_exchange: Option<syntax::config::NamesExchange>,
    /// The SemanticDB occurrences of the unit being finished, `Typed::semanticdb`.
    occurrences: Vec<semanticdb::Occurrences>,
    /// Whether the refusals of checks dotty makes after `PrepJSInterop` wait in
    /// `Typed::late_refusal` (Scala.js).
    pub late_refusals: bool,
    /// Where and why the last unit was refused, the first refusal first: at most one per file and
    /// stage, and per definition the inline calls of which do not expand.
    pub refused: Vec<Recorded>,
    /// Whether a unit whose only refusals suspend some of its files compiles the others without
    /// them, as dotty's run goes on without its suspended units (`Typed::suspended`).
    pub keeps_suspended: bool,
    /// How many files the unit being typed suspended while typing their own trees.
    own_file_suspensions: usize,
    /// The outlines of the unit being finished, `Typed::outlines`.
    outlines: Vec<pickle::Pickled>,
    /// The files of the unit being finished that were suspended while typed and whose declarations
    /// their later run may change, by index; none unless only suspensions refuse files so far.
    undeclared: Option<Vec<usize>>,
    /// The `$N$` names an earlier run of the next unit met; those met so far once it is typed.
    pub met_uniques: MetUniques,
    /// The type errors of the last unit if it was refused for a construct it does not support.
    pub errors: Diagnostics,
    /// The time spent indexing, typing bodies, pickling and finishing the units so far.
    pub timings: timings::Timings,
}

impl Units {
    /// Units whose type errors take precedence over an unsupported construct of the same unit
    /// (stress mode).
    pub fn errors_first() -> Self {
        Self { errors_first: true, ..Self::default() }
    }
}

impl<S> Units<S> {
    /// Sets whether the next units are typed without expanding their inline calls.
    pub fn set_typer_only(&mut self, typer_only: bool) {
        self.typer_only = typer_only;
    }

    /// Removes the object `name` from the root package, and it and the definitions in it from
    /// the script symbols: no later unit refers to them or is told of their names.
    pub fn forget(&mut self, u: &mut Universe, name: &str) {
        let root = u.root();
        let objects: Vec<tasty::SymbolId> =
            [name.to_owned(), format!("{name}$")].iter().flat_map(|n| u.decls_named(root, n)).collect();
        let under = |mut s: tasty::SymbolId| loop {
            if objects.contains(&s) {
                return true;
            }
            let Some(owner) = u.symbol(s).owner else { return false };
            s = owner;
        };
        self.syms.flags.retain(|&s, _| !under(s));
        objects.iter().for_each(|&o| u.unenter(o));
    }
}
