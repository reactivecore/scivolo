//! Lowering typed trees to NIR: ports of dotty's post-typer phases and of Scala Native's NIR
//! generation (ADRs 0010 and 0011).

mod arguments;
mod attributed;
pub mod backend;
mod codegen;
mod compile;
mod definitions;
pub mod directives;
mod dotty_options;
pub mod driver;
mod from_tasty;
mod isolated;
mod options;
pub mod output;
mod panics;
mod phases;
mod profiled;
mod quirk_switches;
mod reporting;
pub mod script;
mod symbols;
mod tasty_nir;
mod tree_check;
mod unit_files;
mod unit_options;
mod units;
mod wconf;

pub use attributed::position;
pub use codegen::names::{mapped as jdk_class_name, unmapped as jdk_class_source_name};
pub use compile::{Refusal, compile, compile_with, lower};
use definitions::Definitions;
pub use definitions::Known;
pub use from_tasty::{Compiled, FromTasty, MacroCalls, SourcedMacros};
pub use isolated::{FileRefusal, Isolated, compile_isolated, compile_sources_isolated, copied};
pub use options::{Options, WCONF_ERROR, WERROR};
pub use output::NirFile;
pub use panics::refusing_panics;
pub use phases::accessor_names::derivable_name;
pub use phases::adapt::erased_type;
pub use phases::elideable::is_pure_constant_operation;
pub use phases::eval_once::is_idempotent;
pub use phases::java_enums::derives_from_java_enum;
pub use phases::mixin::has_body;
pub use phases::prep_js_interop::{
    DEFAULT_MODULE_ID, JS_EXPORT_STATIC, JS_EXPORT_TOP_LEVEL, LoadSpecAnnotation, LoadSpecArg, LoadSpecValue,
    METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX, RESERVED_JS_IDENTIFIERS, annotations_of,
    is_valid_js_global_ref_name, load_spec_annotation,
};
pub use phases::pure_stats::is_pure_statement;
pub use phases::sam::abstract_methods;
pub use phases::same_run::bridges as same_run_bridges;
pub use quirk_switches::QuirkSwitches;
pub use reporting::summary_text;
use rustc_hash::{FxHashMap, FxHashSet};
pub use symbols::{is_erased, is_java_field, is_jdk_object};
use syntax::ast::Span;
use syntax::config::Config;
use syntax::diag::{Diagnostics, Phase};
use syntax::names::{FreshNames, Names};
use syntax::source::Sources;
use tasty::{SymbolId, Universe};
pub use tasty_nir::{CACHE_SOURCE, Declared, TastyFiles, TastyNir};
pub use typer::MetUniques;
use typer::inlining::Lent;
use typer::tpd::{Mark, TNodeId, Tpd};
pub use units::{compile_sources, compile_units};

/// A construct the lowering does not support yet.
#[derive(Debug)]
pub struct Unsupported {
    pub at: Span,
    pub what: String,
    /// Whether the typer refused the construct and let the refusal wait (`Waiting::refusal`).
    pub by_typer: bool,
}

impl Unsupported {
    /// Creates the refusal of construct `what` at `at`.
    pub fn new(at: Span, what: impl Into<String>) -> Self {
        Unsupported { at, what: what.into(), by_typer: false }
    }
}

pub type Result<T> = std::result::Result<T, Unsupported>;

/// The target of the lowered trees, for the phases whose output differs per backend.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Backend {
    Native,
    /// Scala Native, the TASTy of the top-level classes pickled as on the JVM; a file whose classes
    /// are not pickled keeps its NIR. Lowers as `Native`.
    NativeWithTasty,
    Jvm,
    /// Scala.js: lowers as `Jvm` but where dotty's `-scalajs` lowers otherwise.
    Js,
}

impl Backend {
    /// Determines the backend whose phases run: `Native` for `NativeWithTasty`.
    pub fn phases(self) -> Backend {
        match self {
            Backend::NativeWithTasty => Backend::Native,
            other => other,
        }
    }

    /// Tells whether the phases lower as dotty does for the JVM: on the JVM and on Scala.js.
    pub fn as_jvm(self) -> bool {
        matches!(self, Backend::Jvm | Backend::Js)
    }
}

fn unsupported<T>(at: Span, what: impl Into<String>) -> Result<T> {
    Err(Unsupported::new(at, what))
}

/// What every phase works on: the unit's trees and names, and the symbols in `u`.
pub struct Lower<'a> {
    pub u: &'a mut Universe,
    pub tpd: &'a mut Tpd,
    pub names: &'a mut Names,
    pub fresh: &'a mut FreshNames,
    pub sources: Sources<'a>,
    /// The library symbols of the run, lent to each unit's lowering.
    defs: &'a mut Definitions,
    /// Whether the unit's inline calls are still to expand (dotty's PostTyper).
    before_inlining: bool,
    /// The fields `Memoize` made, each with its getter.
    fields: FxHashMap<SymbolId, SymbolId>,
    /// The field `Memoize` made for each getter.
    getter_fields: FxHashMap<SymbolId, SymbolId>,
    /// The bridges `Bridges` made and the `$adapted` methods of lambdas.
    bridges: FxHashSet<SymbolId>,
    /// The varargs forwarders `ElimRepeated` made.
    varargs_forwarders: FxHashSet<SymbolId>,
    /// The bridges of each library class javalib's build compiles with the unit, each with the
    /// member it calls.
    library_bridges: FxHashMap<SymbolId, Vec<(SymbolId, SymbolId)>>,
    /// The extension methods entered for the methods of value classes.
    extensions: FxHashMap<SymbolId, SymbolId>,
    /// The members made for lazy values and local objects.
    lazies: phases::lazy_vals::LazyTables,
    /// What `LambdaLift` records of the local classes and functions it lifts.
    lifted: phases::local_lift::LiftedTables,
    /// The methods whose context closures became parameter clauses: each one's type before, and
    /// how many closures.
    context_results: FxHashMap<SymbolId, (tasty::TypeId, usize)>,
    /// The definitions in moved method bodies given the new method as owner, each with its
    /// owner before (`phases::owners::reown`).
    reowned: FxHashMap<SymbolId, SymbolId>,
    /// The members `Mixin` made in classes.
    mixin: phases::mixin::MixinTables,
    /// The `apply` methods `SpecializeFunctions` made and emptied.
    specialized: phases::specialize::SpecializedApplies,
    /// The constructor each `$superArg$` method of `HoistSuperArgs` took its argument from.
    super_args: FxHashMap<SymbolId, SymbolId>,
    /// What the Scala.js phases record.
    pub js: phases::prep_js_interop::JsTables,
    /// What `Getters` records of the unit's values.
    getters: phases::getters::GetterTables,
    /// The given aliases `UncacheGivenAliases` made methods, lazy values again once lowered.
    uncached_givens: Vec<SymbolId>,
    /// The enclosing instances classes hold, with their accessors.
    outers: phases::explicit_outer::Outers,
    /// The positions of the methods whose symbols dotty places elsewhere than their definitions.
    coords: FxHashMap<SymbolId, Span>,
    files: unit_files::UnitFiles,
    /// The part after the `$$` of the name of each private member made public and of each outer
    /// accessor.
    unexpanded: FxHashMap<SymbolId, String>,
    /// The object class each static member `MoveStatics` moved was defined in.
    moved_from: FxHashMap<SymbolId, SymbolId>,
    /// The member each super accessor of the unit accesses, whether through a named mixin.
    super_accessors: FxHashMap<SymbolId, (SymbolId, bool)>,
    /// The spans of inlined code.
    inlined: phases::drop_inlined::InlinedSpans,
    /// The objects the unit refers to whose creation runs code.
    impure_modules: FxHashSet<SymbolId>,
    erasure: phases::erasure::ErasureState,
    /// The types before erasure of the native intrinsics' calls, with the span of the type
    /// application, by the method reference (nscplugin's `NonErasedType(s)` attachments).
    non_erased: FxHashMap<TNodeId, (Vec<tasty::TypeId>, Span)>,
    tail_vars: phases::tailrec::TailVars,
    moved_stats: phases::companion_order::MovedStats,
    /// The settings of the unit's files.
    options: unit_options::UnitOptions,
    pub backend: Backend,
    /// The warnings the phases report.
    warnings: Diagnostics,
}

/// The NIR files of typed unit `root`, one per top-level name, whose spans are offsets into
/// `sources`, compiled under the settings `cfg`; the phases' warnings go to `warnings`.
pub fn lower_sources(
    u: &mut Universe,
    (tpd, warnings): (&mut Tpd, &mut Diagnostics),
    (root, waiting): (TNodeId, Waiting),
    (names, fresh): (&mut Names, &mut FreshNames),
    (sources, cfg): (Sources, Config),
) -> Result<Vec<NirFile>> {
    let (unit, generate) = ((root, waiting), (Backend::Native, codegen::unit));
    lower_trees_after_prep(u, (tpd, warnings), unit, (names, fresh), (sources, &[cfg]), generate)
}

/// Runs the phases for `backend` over typed unit `root`, compiled under the settings `cfgs` of
/// the files of `sources` in order, whose command-line settings are the first one's, then
/// `generate` over the lowered trees; the phases' warnings go to `warnings`.
pub fn lower_trees<R>(
    u: &mut Universe,
    (tpd, warnings): (&mut Tpd, &mut Diagnostics),
    root: TNodeId,
    (names, fresh): (&mut Names, &mut FreshNames),
    (sources, cfgs): (Sources, &[Config]),
    (backend, generate): (Backend, impl FnOnce(&mut Lower, TNodeId) -> Result<R>),
) -> Result<R> {
    lower_trees_after_prep(
        u,
        (tpd, warnings),
        (root, Waiting::default()),
        (names, fresh),
        (sources, cfgs),
        (backend, generate),
    )
}

/// What the typer left for the lowering of a unit.
#[derive(Default)]
pub struct Waiting {
    /// A refusal the typer let wait, unless `PrepJSInterop` reports errors first (Scala.js).
    refusal: Option<(Span, String)>,
    prepared: Option<Prepared>,
    /// The files of the unit lowered only for the classes of the others, not generated, by index.
    left_out: Vec<usize>,
}

impl Waiting {
    /// Takes what typing the last unit of `units` left in them and in its `typed` trees, whose
    /// files `left_out` are not generated.
    pub fn of(typed: &mut typer::Typed, units: &mut TyperUnits, left_out: Vec<usize>) -> Self {
        let (refusal, prepared) = (typed.late_refusal.take(), units.synthetic_members.0.take());
        Waiting { refusal, prepared, left_out }
    }
}

/// What `Synthesis` leaves for the lowering of a unit.
struct Prepared {
    definitions: Definitions,
    /// The diagnostics of the exporters it defined (Scala.js).
    export_diags: Option<Diagnostics>,
}

/// Runs `lower_trees` with what the typer left `waiting`.
pub fn lower_trees_after_prep<R>(
    u: &mut Universe,
    (tpd, warnings): (&mut Tpd, &mut Diagnostics),
    (root, waiting): (TNodeId, Waiting),
    (names, fresh): (&mut Names, &mut FreshNames),
    (sources, cfgs): (Sources, &[Config]),
    (backend, generate): (Backend, impl FnOnce(&mut Lower, TNodeId) -> Result<R>),
) -> Result<R> {
    let rules = file_match_type_rules(cfgs);
    let outer = std::mem::replace(&mut u.modes.match_type_rules, rules);
    let outer_view = u.set_view(tasty::SymbolView::Lowering);
    let prepared = match waiting.prepared {
        Some(prepared) => Ok(prepared),
        None => definitions(u).map(|definitions| Prepared { definitions, export_diags: None }),
    };
    let lowered = prepared.and_then(|mut prepared| {
        let mut lower = Lower::new((u, &mut prepared.definitions), tpd, (names, fresh), sources);
        lower.js.export_diags = prepared.export_diags;
        let generate = |l: &mut Lower, root| {
            l.drop_files(root, &waiting.left_out);
            generate(l, root)
        };
        lower_with_rules(lower, warnings, (root, waiting.refusal), cfgs, (backend, generate))
    });
    u.set_view(outer_view);
    u.modes.match_type_rules = outer;
    lowered
}

/// The rules that match the match type cases of files compiled under `cfgs`: theirs if they
/// agree, else both, a reduction where they differ refused.
fn file_match_type_rules(cfgs: &[Config]) -> tasty::MatchTypeRules {
    let mut rules = cfgs.iter().map(|c| typer::match_type_rules(c.source_version));
    let first = rules.next().unwrap_or_default();
    match rules.all(|r| r == first) {
        true => first,
        false => tasty::MatchTypeRules::Both,
    }
}

/// Looks up the definitions of a run in `u`, refused if the library lacks one.
fn definitions(u: &mut Universe) -> Result<Definitions> {
    Definitions::new(u).map_err(|what| Unsupported::new(Span::NONE, what))
}

fn lower_with_rules<R>(
    mut l: Lower,
    warnings: &mut Diagnostics,
    (root, late): (TNodeId, Option<(Span, String)>),
    cfgs: &[Config],
    (backend, generate): (Backend, impl FnOnce(&mut Lower, TNodeId) -> Result<R>),
) -> Result<R> {
    l.options = unit_options::UnitOptions::of(cfgs);
    let texts = l.sources.files().iter().map(|(_, file)| file.text.as_str());
    l.options.left_out = cfgs.first().and_then(|c| c.file_group).map_or(Vec::new(), |g| g.left_out(texts));
    l.backend = backend.phases();
    let starts: Vec<_> = l.sources.files().iter().skip(1).map(|&(base, _)| base).collect();
    l.at("lowering", root).record_files(root, &starts);
    let prep = match backend {
        Backend::Js => phases::prep_js_interop::check(l.at("prep_js_interop", root), root),
        _ => Ok(()),
    };
    let late =
        late.map_or(Ok(()), |(at, what)| Err(Unsupported { by_typer: true, ..Unsupported::new(at, what) }));
    phases::inline_traces::transform(l.at("inline_traces", root), root);
    let out = prep
        .and(late)
        .and_then(|()| codegen::annotations::check_annotations(l.at("check_annotations", root), root))
        .and_then(|()| phases::run(&mut l, root))
        .and_then(|()| l.at("codegen", root).reporting_in(Phase::AfterErasure, |l| generate(l, root)));
    l.at("lowering", root);
    phases::recache_given_aliases(&mut l);
    phases::restore_context_results(&mut l);
    phases::restore_outer_ctors(&mut l);
    phases::infinite_recursion::drop_hidden(warnings, &mut l.warnings);
    warnings.items.append(&mut l.warnings.items);
    warnings.sort_by_phase();
    warnings.stop_after_errors();
    l.u.elide_opaques(false);
    if std::mem::take(&mut l.u.budgets.erasure_exhausted) {
        return unsupported(Span::NONE, tasty::ARRAY_OF_ITSELF);
    }
    if std::mem::take(&mut l.u.budgets.aliases_exhausted) {
        return unsupported(Span::NONE, tasty::ALIASES_TOO_DEEP);
    }
    if std::mem::take(&mut l.u.budgets.subtypes_exhausted) {
        return unsupported(Span::NONE, tasty::SUBTYPES_TOO_DEEP);
    }
    if std::mem::take(&mut l.u.budgets.betas_exhausted) {
        return unsupported(Span::NONE, tasty::BETAS_TOO_DEEP);
    }
    match std::mem::take(&mut l.u.budgets.reductions_exhausted) {
        true => unsupported(Span::NONE, "match type reduction over the reduction budget"),
        false => out,
    }
}

/// Typer units whose synthetic members are added before their inline calls expand.
pub type TyperUnits = typer::Units<Synthesis>;

/// Adds the synthetic members of a unit, on Scala.js then the exporters of `PrepJSInterop`, which
/// runs before pickling; holds what it left for the lowering of the last unit until that takes it.
#[derive(Default)]
pub struct Synthesis(Option<Prepared>);

impl typer::SyntheticMembers for Synthesis {
    fn add(
        &mut self,
        (u, tpd, names, fresh): Lent<'_>,
        root: TNodeId,
        files: &typer::SourceFiles,
    ) -> std::result::Result<(), (Span, String)> {
        let sources =
            Sources::new(files.sources.iter().map(|(f, _)| f)).map_err(|what| (Span::NONE, what))?;
        let prepare = || {
            let mut definitions = definitions(u)?;
            let mut l = Lower::new((u, &mut definitions), tpd, (names, fresh), sources);
            l.before_inlining = true;
            l.options.capture_checked = unit_options::capture_checked(&files.cfgs);
            l.record_files(root, &files.starts);
            phases::synthetic::add_all(&mut l, root)?;
            let mut export_diags = None;
            if l.u.modes.scala_js {
                l.warnings = Diagnostics::default();
                phases::prep_js_interop::add_exporters(&mut l, root)?;
                export_diags = Some(std::mem::take(&mut l.warnings));
            }
            Ok(Prepared { definitions, export_diags })
        };
        self.0 = Some(prepare().map_err(|e: Unsupported| (e.at, e.what))?);
        Ok(())
    }
}

impl<'a> Lower<'a> {
    fn new(
        (u, defs): (&'a mut Universe, &'a mut Definitions),
        tpd: &'a mut Tpd,
        (names, fresh): (&'a mut Names, &'a mut FreshNames),
        sources: Sources<'a>,
    ) -> Self {
        Lower {
            u,
            tpd,
            names,
            fresh,
            sources,
            defs,
            before_inlining: false,
            fields: FxHashMap::default(),
            getter_fields: FxHashMap::default(),
            bridges: FxHashSet::default(),
            varargs_forwarders: FxHashSet::default(),
            library_bridges: FxHashMap::default(),
            extensions: FxHashMap::default(),
            lazies: Default::default(),
            lifted: Default::default(),
            context_results: FxHashMap::default(),
            reowned: FxHashMap::default(),
            mixin: Default::default(),
            specialized: Default::default(),
            super_args: FxHashMap::default(),
            js: Default::default(),
            getters: Default::default(),
            uncached_givens: Vec::new(),
            outers: Default::default(),
            coords: FxHashMap::default(),
            files: Default::default(),
            unexpanded: FxHashMap::default(),
            moved_from: FxHashMap::default(),
            super_accessors: FxHashMap::default(),
            inlined: Default::default(),
            impure_modules: FxHashSet::default(),
            erasure: Default::default(),
            non_erased: FxHashMap::default(),
            tail_vars: Default::default(),
            moved_stats: Default::default(),
            options: Default::default(),
            backend: Backend::Native,
            warnings: Diagnostics::default(),
        }
    }

    /// Whether `while` loop `t` has no condition (dotty's `WhileDo(EmptyTree, _)`).
    pub fn is_endless_loop(&self, t: TNodeId) -> bool {
        self.tpd.has_mark(t, Mark::EndlessLoop)
    }

    /// Runs `run` and marks the diagnostics it reports as of `phase`.
    pub fn reporting_in<R>(&mut self, phase: Phase, run: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.warnings.items.len();
        let result = run(self);
        self.warnings.items[before..].iter_mut().for_each(|d| d.phase = phase);
        result
    }

    /// Reports compile error `message` at `at`, as dotty's `report.error` in a phase or backend
    /// does; the unit is then refused with its errors. An error whose span overlaps that of an
    /// error reported before is dropped (dotty's `UniqueMessagePositions`).
    pub fn report_error(&mut self, at: Span, message: impl Into<syntax::diag::Message>) {
        let message = message.into();
        if !at.exists() {
            return self.warnings.error_unpositioned(message);
        }
        let overlaps = |d: &&syntax::diag::Diagnostic| {
            d.level == syntax::diag::Level::Error
                && d.offset.is_some()
                && d.start <= at.end()
                && at.start() <= d.end
        };
        if !self.warnings.items.iter().any(|d| overlaps(&d)) {
            self.warnings.error_at(at.start(), at.end(), at.point(), message);
        }
    }

    /// Whether `m` is a bridge `Bridges` made or a lambda's `$adapted` method.
    pub fn is_bridge(&self, m: SymbolId) -> bool {
        self.bridges.contains(&m)
    }

    /// Whether class `c` is anonymous, also once lifted out of a method.
    pub fn is_anonymous_class(&self, c: SymbolId) -> bool {
        let name = self.lifted.local_names.get(&c).unwrap_or(&self.u.symbol(c).name);
        name.starts_with(names::nme::ANON_CLASS)
    }

    /// Whether class `c` is an object's class, also once lifted out of a method.
    pub fn is_object_class(&self, c: SymbolId) -> bool {
        let lifted = self.lifted.local_names.get(&c).is_some_and(|n| tasty::module_name(n).is_some());
        self.u.is_module_class(c) || lifted && self.u.symbol(c).flags.has(tasty::tags::FINAL)
    }

    /// Whether `p` is a parameter of a lifted local class's constructor taking a captured value.
    pub fn is_captured_param(&self, p: SymbolId) -> bool {
        self.lifted.captured_params.values().chain(self.lifted.secondary_params.values()).any(|&q| q == p)
    }

    /// Counts the parameters of constructor `ctor` of a lifted local class taking captured values.
    pub fn captured_param_count(&self, ctor: SymbolId) -> usize {
        let params = self.lifted.captured_params.values().chain(self.lifted.secondary_params.values());
        params.filter(|&&p| self.u.symbol(p).owner == Some(ctor)).count()
    }

    /// Whether `m` is the accessor of the outer instance `ExplicitOuter` made.
    pub fn is_outer_accessor(&self, m: SymbolId) -> bool {
        self.outers.accessors.values().any(|&a| a == m)
    }

    /// Gives the extension method the body of value class method `m` was moved to, if it was.
    pub fn extension_of(&self, m: SymbolId) -> Option<SymbolId> {
        self.extensions.get(&m).copied()
    }

    /// Gives the value class method whose body extension method `m` holds, if it is one.
    pub fn extended_method(&self, m: SymbolId) -> Option<SymbolId> {
        self.extensions.iter().find(|&(_, &e)| e == m).map(|(&from, _)| from)
    }

    /// Whether `m` is a value class's extension method `ExtensionMethods` made.
    pub fn is_extension_method(&self, m: SymbolId) -> bool {
        self.extensions.values().any(|&e| e == m)
    }

    /// Whether `m` is a varargs forwarder `ElimRepeated` made (dotty's `JavaVarargs`).
    pub fn is_varargs_forwarder(&self, m: SymbolId) -> bool {
        self.varargs_forwarders.contains(&m)
    }

    /// Whether the unit is compiled with `-Yexplicit-nulls`.
    pub fn explicit_nulls(&self) -> bool {
        self.options.explicit_nulls
    }

    /// The lazy value of a class whose `$lzyINIT` method is `init`.
    pub fn lazy_accessor_of(&self, init: SymbolId) -> Option<SymbolId> {
        self.lazies.members.iter().find(|(_, m)| m.init == init).map(|(&a, _)| a)
    }

    /// Whether `t` was inlined from another source and given the span of the inline call.
    pub fn is_from_other_source(&self, t: TNodeId) -> bool {
        self.inlined.own.contains_key(&t)
    }

    /// Gives the accessor of local lazy value or object `v`, or of the one whose `$lzyINIT`
    /// method `v` is, if it is one.
    pub fn local_lazy_accessor(&self, v: SymbolId) -> Option<SymbolId> {
        self.lazies.locals.get(&v).copied()
    }

    /// Whether local `v` holds a local lazy value, a variable in dotty's trees.
    pub fn is_local_lazy_holder(&self, v: SymbolId) -> bool {
        self.lazies.local_holders.contains_key(&v)
    }

    /// Whether `LambdaLift` lifted method `m` out of a term.
    pub fn is_lifted(&self, m: SymbolId) -> bool {
        self.lifted.from.contains_key(&m)
    }

    /// Determines the owner `s` was defined in: the object class of a static member `MoveStatics`
    /// moved, else its owner (dotty's `initial.owner`).
    pub fn initial_owner(&self, s: SymbolId) -> Option<SymbolId> {
        self.moved_from.get(&s).copied().or(self.u.symbol(s).owner)
    }

    /// Checks whether `MoveStatics` moved `s` from its object to the companion class.
    pub fn is_moved_static(&self, s: SymbolId) -> bool {
        self.moved_from.contains_key(&s)
    }

    /// Determines the owner `s` has in the source: the object class of a static member `MoveStatics`
    /// moved, else its `original_owner`.
    pub fn written_owner(&self, s: SymbolId) -> Option<SymbolId> {
        self.moved_from.get(&s).copied().or_else(|| self.original_owner(s))
    }

    /// The member super accessor `acc` accesses.
    pub fn super_accessed(&self, acc: SymbolId) -> Option<SymbolId> {
        self.super_accessors.get(&acc).map(|&(m, _)| m)
    }

    /// The accessors `SuperAccessors` made in the unit.
    pub fn super_accessors(&self) -> impl Iterator<Item = SymbolId> + '_ {
        self.super_accessors.keys().copied()
    }

    /// Determines whether `t` was inlined from another file or source, and its span there if
    /// known (dotty's `reposition` keeps that of a `DefTree`).
    pub fn foreign_span(&self, t: TNodeId) -> Option<Span> {
        self.inlined.foreign.get(&t).copied()
    }

    /// The owner of `s`, of a lifted local class or a definition in a moved method body the one
    /// before (dotty's `originalOwner`).
    pub fn original_owner(&self, s: SymbolId) -> Option<SymbolId> {
        let before = self.lifted.local_classes.get(&s).or_else(|| self.reowned.get(&s));
        before.copied().or(self.u.symbol(s).owner)
    }

    /// Gives the class `LambdaLift` lifted local class `c` into (dotty's owner after
    /// `LambdaLift`), if it lifted it.
    pub fn lifted_owner(&self, c: SymbolId) -> Option<SymbolId> {
        self.lifted.owners.get(&c).copied()
    }

    /// Gives the constructor whose super call argument `$superArg$` method `m` holds, if it is one.
    pub fn super_arg_constructor(&self, m: SymbolId) -> Option<SymbolId> {
        self.super_args.get(&m).copied()
    }

    /// Whether `apply` method `m` had its body moved to a specialized `apply$mc…$sp`.
    pub fn is_moved_to_specialized(&self, m: SymbolId) -> bool {
        self.specialized.moved.contains(&m)
    }

    /// Gives the owner `s` had before it became a local of a constructor, as a `private val` only
    /// its constructor reads and the classes its initializer defines (dotty's `originalOwner`).
    pub fn owner_before_constructors(&self, s: SymbolId) -> Option<SymbolId> {
        self.getters.owners_before.get(&s).copied()
    }

    /// The method local function `f` became when `LambdaLift` lifted it, else `f`.
    pub fn lifted_method(&self, f: SymbolId) -> SymbolId {
        self.lifted.to.get(&f).copied().unwrap_or(f)
    }

    /// Determines the part after the `$$` of the expanded name of member `s`, a private member
    /// made public or an outer accessor: `$outer` of `p$O$$$$outer` (dotty's `unexpandedName`).
    pub fn unexpanded_name(&self, s: SymbolId) -> Option<&str> {
        self.unexpanded.get(&s).map(String::as_str)
    }

    /// The trait member that mixin accessor or forwarder `m` copies or calls.
    pub fn mixed_in_from(&self, m: SymbolId) -> Option<SymbolId> {
        self.mixin.accessors.get(&m).or_else(|| self.mixin.forwarders.get(&m)).copied()
    }

    /// Whether `m` is a method that calls a trait's (dotty's `MixedIn`), not the accessor of a trait's
    /// value.
    pub fn is_mixin_forwarder(&self, m: SymbolId) -> bool {
        self.mixin.forwarders.contains_key(&m)
    }

    /// The JDK trait method that forwarder `m` calls.
    pub fn jdk_forwarded_from(&self, m: SymbolId) -> Option<SymbolId> {
        self.mixin.jdk_forwarders.get(&m).copied()
    }

    /// Determines the member whose annotations `m` carries: the trait member of a mixin accessor
    /// or forwarder (dotty's `mkForwarderSym`), the method of an extension method
    /// (`ExtensionMethods`), else `m`.
    pub fn annotations_holder(&self, m: SymbolId) -> SymbolId {
        let extended = || self.extended_method(m);
        self.mixed_in_from(m).or_else(extended).unwrap_or(m)
    }

    /// Whether `m` is the method of a closure a bridge returns (dotty's `Bridges.etaExpand`).
    pub fn is_bridge_closure(&self, m: SymbolId) -> bool {
        let mut from = self.lifted.from.get(&m);
        while let Some(f) = from {
            if self.bridges.contains(f) {
                return true;
            }
            from = self.lifted.from.get(f);
        }
        false
    }

    /// Determines the type of `m` as a member of class `class` before its context closures became
    /// parameter clauses, if they did.
    pub fn unflattened_info(&mut self, class: SymbolId, m: SymbolId) -> Option<tasty::TypeId> {
        let &(before, _) = self.context_results.get(&m)?;
        let owner = self.u.symbol(m).owner.filter(|&o| o != class && self.u.is_class(o));
        let Some(owner) = owner else { return Some(before) };
        let this = self.u.this_type(class);
        Some(self.u.as_seen_from(before, this, owner))
    }

    /// Whether `m` is an accessor `Mixin` made for a trait value, not a forwarder.
    pub fn is_mixin_accessor(&self, m: SymbolId) -> bool {
        self.mixin.accessors.contains_key(&m)
    }

    /// The name of `s`, of a lifted local class the one before lifting.
    pub fn original_name(&self, s: SymbolId) -> &str {
        self.lifted.local_names.get(&s).unwrap_or(&self.u.symbol(s).name)
    }

    /// Whether `field` holds a thread-safe lazy value of a class.
    pub fn is_thread_safe_lazy_field(&self, field: SymbolId) -> bool {
        self.lazies.thread_safe_fields.contains(&field)
    }

    /// The getter `Memoize` made field `field` for, or the accessor of the lazy value it holds.
    pub fn field_getter(&self, field: SymbolId) -> Option<SymbolId> {
        let getter = self.fields.get(&field).copied().filter(|&g| g != field);
        getter.or_else(|| self.lazies.field_accessors.get(&field).copied())
    }

    /// The field holding the lazy value of accessor `accessor`.
    pub fn lazy_field(&self, accessor: SymbolId) -> Option<SymbolId> {
        self.lazies.members.get(&accessor).map(|m| m.field)
    }

    /// Whether `Memoize` made a field for getter `getter`.
    pub fn has_field(&self, getter: SymbolId) -> bool {
        self.getter_fields.get(&getter).is_some_and(|f| *f != getter && self.fields.get(f) == Some(&getter))
    }

    /// Whether `Getters` left value `s` a field without a getter.
    pub fn is_getterless_field(&self, s: SymbolId) -> bool {
        self.fields.get(&s) == Some(&s)
    }

    /// Whether `s` is the field `x$lzyN` or the flag `xbitmap$N` of a lazy value.
    pub fn is_lazy_storage(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        let base = sym.name.trim_end_matches(|c: char| c.is_ascii_digit());
        let flag = sym.flags.has(tasty::tags::SYNTHETIC)
            && base.len() < sym.name.len()
            && base.ends_with(names::name_kinds::BITMAP_PREFIX);
        flag || self.lazies.field_accessors.contains_key(&s)
    }

    /// Whether erasure typed the branches of conditional or `try` `t` against a reference, its
    /// type's value class then boxed.
    pub fn has_boxed_type(&self, t: TNodeId) -> bool {
        self.tpd.has_mark(t, Mark::BoxedType)
    }
}
