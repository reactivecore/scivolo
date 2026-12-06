//! Lowering typed trees to NIR: ports of dotty's post-typer phases and of Scala Native's NIR
//! generation (ADRs 0010 and 0011).

mod attributed;
pub mod backend;
mod codegen;
mod compile;
mod definitions;
pub mod directives;
pub mod driver;
mod from_tasty;
mod isolated;
mod options;
mod panics;
mod wconf;
pub use wconf::with_wconf_warning;
pub mod output;
mod phases;
mod quirk_switches;
pub mod script;
mod symbols;
mod tasty_nir;
mod tree_check;
mod unit_files;
mod units;

pub use attributed::position;
pub use codegen::names::{mapped as jdk_class_name, unmapped as jdk_class_source_name};
pub use compile::{Refusal, compile, compile_with, lower};
use definitions::Definitions;
pub use definitions::{Known, boxed_class};
pub use from_tasty::{Compiled, FromTasty, MacroCalls, SourcedMacros};
pub use isolated::{FileRefusal, Isolated, compile_isolated, compile_sources_isolated, copied};
pub use options::{Options, UNSUPPORTED_FATAL_WARNINGS, UNSUPPORTED_JAVA_OUTPUT_VERSION, with_deprecations};
pub use output::NirFile;
pub use panics::refusing_panics;
pub use phases::adapt::erased_type;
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
use rustc_hash::{FxHashMap, FxHashSet};
pub use symbols::{is_erased, is_java_field, is_jdk_object};
use syntax::ast::Span;
use syntax::config::Config;
use syntax::diag::Diagnostics;
use syntax::names::{FreshNames, Names};
use syntax::source::Sources;
use tasty::{SymbolId, Universe};
pub use tasty_nir::{CACHE_SOURCE, TastyFiles, TastyNir};
use typer::inlining::Lent;
use typer::tpd::{TNodeId, Tpd};
pub use units::{compile_sources, compile_units};

/// A construct the lowering does not support yet.
#[derive(Debug)]
pub struct Unsupported {
    pub at: Span,
    pub what: String,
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
    Err(Unsupported { at, what: what.into() })
}

/// What every phase works on: the unit's trees and names, and the symbols in `u`.
pub struct Lower<'a> {
    pub u: &'a mut Universe,
    pub tpd: &'a mut Tpd,
    pub names: &'a mut Names,
    pub fresh: &'a mut FreshNames,
    pub sources: Sources<'a>,
    defs: Definitions,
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
    /// The fields `LazyVals` made for lazy values, in order.
    lazy_fields: Vec<phases::lazy_vals::LazyField>,
    /// The symbols of `lazy_fields`.
    thread_safe_lazy_fields: FxHashSet<SymbolId>,
    /// The `$lzyINIT` method and field of each class lazy value's accessor.
    lazy_members: FxHashMap<SymbolId, phases::lazy_vals::LazyMembers>,
    /// The accessor of each field of `lazy_members`.
    lazy_field_accessors: FxHashMap<SymbolId, SymbolId>,
    /// The accessors of local lazy values, before and after `LambdaLift`.
    local_lazy_accessors: FxHashSet<SymbolId>,
    /// The holders of local lazy values, variables in dotty's trees (`containerFlags`), each with
    /// its coordinate, the span of the value's definition.
    local_lazy_holders: FxHashMap<SymbolId, Span>,
    /// The coordinate of the local of each local JS class's value, the span of the class's
    /// definition (Scala.js).
    js_class_local_coords: FxHashMap<SymbolId, Span>,
    /// The accessor of each local object, by its value.
    local_objects: FxHashMap<SymbolId, SymbolId>,
    /// The accessor of each local lazy value or object, by its value and by its `$lzyINIT` method.
    local_lazies: FxHashMap<SymbolId, SymbolId>,
    /// The fields of lifted local classes holding the values they capture, each with the
    /// constructor parameter setting it.
    proxies: Vec<(SymbolId, SymbolId)>,
    /// The field of each lifted local class holding a value it captures, by class and value.
    captured_fields: FxHashMap<(SymbolId, SymbolId), SymbolId>,
    /// The methods whose context closures became parameter clauses: each one's type before, and
    /// how many closures.
    context_results: FxHashMap<SymbolId, (tasty::TypeId, usize)>,
    /// The constructor parameter of each lifted local class standing for a value it captures,
    /// by class and value.
    captured_params: FxHashMap<(SymbolId, SymbolId), SymbolId>,
    /// The parameter of each secondary constructor of a lifted local class standing for a value
    /// it captures, by constructor and value.
    secondary_params: FxHashMap<(SymbolId, SymbolId), SymbolId>,
    /// The methods of local traits taking the local values they use first: each one's type
    /// before, and the values with the parameters standing for them.
    trait_methods: FxHashMap<SymbolId, (tasty::TypeId, Vec<(SymbolId, SymbolId)>)>,
    /// The methods of local traits each class gets forwarders to, decided before `LambdaLift`.
    trait_forwards: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// The casts phases make that codegen keeps even to a supertype (dotty's `cast`).
    explicit_casts: FxHashSet<TNodeId>,
    /// The casts of `null` codegen keeps: unboxed nulls of value classes.
    null_casts: FxHashSet<TNodeId>,
    /// The trees whose types erase with value classes boxed: type trees of ascriptions (dotty's
    /// `Typed` of a cast), conditionals and `try`s typed against a reference (`erasedLub`).
    boxed_types: FxHashSet<TNodeId>,
    /// The static references `SelectStatic` made of selections (dotty's new `ref`s and blocks).
    static_selects: FxHashSet<TNodeId>,
    /// The qualifiers `SelectStatic` kept as statements, after `PureStats`.
    static_qualifiers: FxHashSet<TNodeId>,
    /// The local classes lifted out of blocks, each with its owner before.
    local_classes: FxHashMap<SymbolId, SymbolId>,
    /// The definitions in moved method bodies given the new method as owner, each with its
    /// owner before (`phases::owners::reown`).
    reowned: FxHashMap<SymbolId, SymbolId>,
    /// The local classes renamed when lifted, each with its name before.
    local_names: FxHashMap<SymbolId, String>,
    /// The local classes renamed when lifted, each with the class it was lifted into.
    lifted_owners: FxHashMap<SymbolId, SymbolId>,
    /// The classes of local objects lifted out of blocks, no longer objects.
    lifted_objects: FxHashSet<SymbolId>,
    /// The `while` loops without a condition (dotty's `WhileDo(EmptyTree, _)`) that phases made.
    endless_loops: FxHashSet<TNodeId>,
    /// The type quotes `Splicing` gave the tags of types of their quote, pickled even when
    /// one tag's type.
    spliced_type_quotes: FxHashSet<TNodeId>,
    /// The accessors `Mixin` made in classes for the values of their traits, without a position.
    mixed_in: FxHashSet<SymbolId>,
    /// Those accessors, each with the trait member it copies.
    mixed_from: FxHashMap<SymbolId, SymbolId>,
    /// The specialized `apply` methods `SpecializeFunctions` made, without a position.
    specialized: FxHashSet<SymbolId>,
    /// The constructor each `$superArg$` method of `HoistSuperArgs` took its argument from.
    super_args: FxHashMap<SymbolId, SymbolId>,
    /// The `apply` methods whose bodies `SpecializeFunctions` moved to specialized ones.
    moved_to_specialized: FxHashSet<SymbolId>,
    /// The owner of each field made a local of its class's constructor, and of each symbol
    /// declared in such a field, before.
    owners_before_constructors: FxHashMap<SymbolId, SymbolId>,
    /// The names of the field and `$lzyINIT` method of each lazy value a class gets from a trait
    /// member, by class and member.
    mixed_in_lazy_names: FxHashMap<(SymbolId, SymbolId), (String, String)>,
    /// The method each forwarder `Mixin` made calls, but for a JDK trait's.
    forwarded: FxHashMap<SymbolId, SymbolId>,
    /// The JDK trait method each forwarder `Mixin` made calls.
    jdk_forwarded: FxHashMap<SymbolId, SymbolId>,
    /// The JS class whose value each field `ExplicitJSClasses` made in a JS type holds.
    pub js_class_fields: FxHashMap<SymbolId, SymbolId>,
    /// The `js.Symbol` value each member's `@JSName` names, as `PrepJSInterop` read it.
    pub js_name_symbols: FxHashMap<SymbolId, SymbolId>,
    /// The string constant each member's `@JSName` names, as `PrepJSInterop` read it.
    pub js_name_strings: FxHashMap<SymbolId, String>,
    /// The span of each getter's right-hand side as `Getters` made it, its point at its start.
    getter_rhs: FxHashMap<SymbolId, Span>,
    /// The given aliases `UncacheGivenAliases` made methods, lazy values again once lowered.
    uncached_givens: Vec<SymbolId>,
    /// The field, unless dropped, and constructor parameter of each class holding its enclosing
    /// instance.
    outers: FxHashMap<SymbolId, (Option<SymbolId>, SymbolId)>,
    /// The accessor of the enclosing instance of each class needing one.
    outer_accessors: FxHashMap<SymbolId, SymbolId>,
    /// The anonymous local classes holding their enclosing instance without an accessor, each
    /// with its definition and the name an accessor gets should a lifted method need one.
    accessorless_outers: FxHashMap<SymbolId, (TNodeId, String)>,
    /// The positions of the methods whose symbols dotty places elsewhere than their definitions.
    coords: FxHashMap<SymbolId, Span>,
    /// The diagnostics of the exports of the unit if its exporters were defined before pickling,
    /// which `PrepJSInterop` reports.
    export_diags: Option<Diagnostics>,
    /// The local functions of classes in local classes that read values captured by an enclosing
    /// local class, each with that class, which they are lifted into (dotty's `narrowLogicOwner`).
    narrowed: FxHashMap<SymbolId, SymbolId>,
    /// The reads redirected through `this` of the class a narrowed function is lifted into, by
    /// the innermost function they are in; taken by `narrowed::check`.
    narrowed_reads: FxHashMap<SymbolId, Vec<phases::nested_reads::NarrowedRead>>,
    /// The file of the unit each top-level class is defined in.
    class_files: FxHashMap<SymbolId, usize>,
    /// The offsets the unit's files start at, but the first.
    file_starts: Vec<syntax::source::Offset>,
    /// The term each method `LambdaLift` lifted was defined in.
    lifted_from: FxHashMap<SymbolId, SymbolId>,
    /// The part after the `$$` of the name of each private member made public and of each outer
    /// accessor.
    unexpanded: FxHashMap<SymbolId, String>,
    /// The qualifiers made where dotty refers by an identifier whose type holds the prefix, as the
    /// object in the forwarders of a value class's methods.
    implicit_qualifiers: FxHashSet<TNodeId>,
    /// The casts whose operand erasure drops, which lifted functions do not capture.
    dropped_operands: FxHashSet<TNodeId>,
    /// The closures `ElimByName` made of by-name arguments, typed `() ?=> T` in dotty.
    by_name_closures: FxHashSet<TNodeId>,
    /// The object class each static member `MoveStatics` moved was defined in.
    moved_from: FxHashMap<SymbolId, SymbolId>,
    /// The method each function `LambdaLift` lifted became.
    lifted_to: FxHashMap<SymbolId, SymbolId>,
    /// The member each super accessor of the unit accesses, whether through a named mixin.
    super_accessors: FxHashMap<SymbolId, (SymbolId, bool)>,
    /// The span of the outermost `Inlined` tree without bindings each tree was the expansion of.
    inlined_spans: FxHashMap<TNodeId, Span>,
    /// The spans in another source of the trees `drop_inlined` gave the span of an inline call.
    own_spans: FxHashMap<TNodeId, Span>,
    /// The trees `drop_inlined` gave the span of an inline call with their span in another file or
    /// source (of a pattern-bound value's initializer, that of its pattern); `Span::NONE` for the
    /// value definitions later phases made there without one.
    foreign_spans: FxHashMap<TNodeId, Span>,
    /// The blocks `drop_inlined` made of `Inlined` trees with bindings.
    inlined_blocks: FxHashSet<TNodeId>,
    /// The start of the outermost inline call each definition of an expansion was inlined at.
    inlined_at: FxHashMap<SymbolId, syntax::source::Offset>,
    /// The objects the unit refers to whose creation runs code.
    impure_modules: FxHashSet<SymbolId>,
    /// The method or constructor whose trees `Erasure` types, owning the values it defines.
    erasure_owner: Option<SymbolId>,
    /// The values `ev$N` not yet renumbered, with their spans, whether `Erasure` made them.
    evaluated_once: Vec<(SymbolId, Span, bool)>,
    /// The trees `FirstTransform` made of named arguments (dotty's `WasNamedArg`).
    was_named_args: FxHashSet<TNodeId>,
    /// The local methods, lambdas among them, in the values `PatternMatcher` binds, which
    /// `Erasure` sees owned by the value.
    in_match_values: FxHashSet<SymbolId>,
    /// The types before erasure of the native intrinsics' calls, with the span of the type
    /// application, by the method reference (nscplugin's `NonErasedType(s)` attachments).
    non_erased: FxHashMap<TNodeId, (Vec<tasty::TypeId>, Span)>,
    /// The variables `TailRec` named for members before `LambdaLift`, by parameter, and by
    /// method for the receiver.
    tail_vars: FxHashMap<SymbolId, SymbolId>,
    /// The variables `TailRec` made in local methods or named for members, which `LambdaLift`
    /// passes by value.
    tail_locals: FxHashSet<SymbolId>,
    /// The object classes `FirstTransform` moved after their companion classes, with their spans
    /// and the end of that class.
    moved_classes: Vec<(SymbolId, Span, syntax::source::Offset)>,
    /// The packages whose top-level definitions dotty's `Desugar` moves into a package object.
    package_layouts: Vec<phases::package_order::PackageLayout>,
    /// `-Yexplicit-nulls`.
    explicit_nulls: bool,
    /// Not `-Xmixin-force-forwarders:false`.
    force_forwarders: bool,
    /// `Config::check_trees`: the lowered trees are checked (`tree_check`).
    check_trees: bool,
    /// Whether each file of the unit keeps capture-set annotations as types in TASTy, by index.
    compact_annotations: Vec<bool>,
    /// Whether each file of the unit is capture-checked, by index.
    capture_checked: Vec<bool>,
    pub backend: Backend,
    /// The warnings the phases report.
    warnings: Diagnostics,
}

const _: () = {
    const fn send_sync<T: Send + Sync>() {}
    send_sync::<Lower<'static>>();
};

/// The NIR files of typed unit `root`, one per top-level name, whose spans are offsets into
/// `sources`, compiled under the settings `cfg`; the phases' warnings go to `warnings`.
pub fn lower_sources(
    u: &mut Universe,
    (tpd, warnings): (&mut Tpd, &mut Diagnostics),
    root: TNodeId,
    (names, fresh): (&mut Names, &mut FreshNames),
    (sources, cfg): (Sources, Config),
) -> Result<Vec<NirFile>> {
    let generate = (Backend::Native, codegen::unit);
    lower_trees(u, (tpd, warnings), root, (names, fresh), (sources, &[cfg]), generate)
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

/// What the typer left for the lowering of a unit on Scala.js.
#[derive(Default)]
pub struct Waiting {
    /// A refusal the typer let wait, unless `PrepJSInterop` reports errors first.
    pub refusal: Option<(Span, String)>,
    /// The diagnostics of the exporters the typer defined (`Typed::export_diags`).
    pub export_diags: Option<Diagnostics>,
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
    let lowered = lower_with_rules(
        u,
        (tpd, warnings),
        (root, waiting),
        (names, fresh),
        (sources, cfgs),
        (backend, generate),
    );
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

fn lower_with_rules<R>(
    u: &mut Universe,
    (tpd, warnings): (&mut Tpd, &mut Diagnostics),
    (root, waiting): (TNodeId, Waiting),
    (names, fresh): (&mut Names, &mut FreshNames),
    (sources, cfgs): (Sources, &[Config]),
    (backend, generate): (Backend, impl FnOnce(&mut Lower, TNodeId) -> Result<R>),
) -> Result<R> {
    let mut l = Lower::new(u, tpd, (names, fresh), sources)?;
    l.export_diags = waiting.export_diags;
    let cfg = cfgs.first().copied().unwrap_or_default();
    l.explicit_nulls = cfg.explicit_nulls;
    l.force_forwarders = cfg.force_forwarders;
    l.check_trees = cfgs.iter().any(|c| c.check_trees);
    l.compact_annotations = cfgs.iter().map(|c| c.source_version.enables_compact_annotation()).collect();
    l.capture_checked = cfgs.iter().map(|c| c.features.capture_checking()).collect();
    l.backend = backend.phases();
    let starts: Vec<_> = l.sources.files().iter().skip(1).map(|&(base, _)| base).collect();
    l.record_files(root, &starts);
    let prep = match backend {
        Backend::Js => phases::prep_js_interop::check(&mut l, root),
        _ => Ok(()),
    };
    let late = waiting.refusal.map_or(Ok(()), |(at, what)| unsupported(at, what));
    let out = prep
        .and(late)
        .and_then(|()| codegen::annotations::check_annotations(&mut l, root))
        .and_then(|()| phases::run(&mut l, root))
        .and_then(|()| generate(&mut l, root));
    phases::recache_given_aliases(&mut l);
    warnings.items.append(&mut l.warnings.items);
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
    match std::mem::take(&mut l.u.budgets.reductions_exhausted) {
        true => unsupported(Span::NONE, "match type reduction over the reduction budget"),
        false => out,
    }
}

/// Typer units whose synthetic members are added before their inline calls expand.
pub fn typer_units() -> typer::Units {
    let mut units = typer::Units::default();
    units.synthetic_members = Some(synthetic_members);
    units
}

/// Adds the synthetic members of the classes of typed unit `root` (dotty's `SyntheticMembers` as
/// PostTyper runs it), on Scala.js then the exporters of `PrepJSInterop`, which runs before
/// pickling, with the diagnostics of their exports.
fn synthetic_members(
    lent: Lent<'_>,
    root: TNodeId,
    files: &typer::SourceFiles,
) -> std::result::Result<Option<Diagnostics>, (Span, String)> {
    let (u, tpd, names, fresh) = lent;
    let sources = Sources::new(files.sources.iter().map(|(f, _)| f)).map_err(|what| (Span::NONE, what))?;
    Lower::new(u, tpd, (names, fresh), sources)
        .and_then(|mut l| {
            l.before_inlining = true;
            l.capture_checked = files.cfgs.iter().map(|c| c.features.capture_checking()).collect();
            l.record_files(root, &files.starts);
            phases::synthetic::add_all(&mut l, root)?;
            if !l.u.modes.scala_js {
                return Ok(None);
            }
            l.warnings = Diagnostics::default();
            phases::prep_js_interop::add_exporters(&mut l, root)?;
            Ok(Some(std::mem::take(&mut l.warnings)))
        })
        .map_err(|e| (e.at, e.what))
}

impl<'a> Lower<'a> {
    fn new(
        u: &'a mut Universe,
        tpd: &'a mut Tpd,
        (names, fresh): (&'a mut Names, &'a mut FreshNames),
        sources: Sources<'a>,
    ) -> Result<Self> {
        let defs = Definitions::new(u).map_err(|what| Unsupported { at: Span::NONE, what })?;
        Ok(Lower {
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
            lazy_fields: Vec::new(),
            thread_safe_lazy_fields: FxHashSet::default(),
            lazy_members: FxHashMap::default(),
            lazy_field_accessors: FxHashMap::default(),
            local_objects: FxHashMap::default(),
            local_lazies: FxHashMap::default(),
            local_lazy_accessors: FxHashSet::default(),
            local_lazy_holders: FxHashMap::default(),
            js_class_local_coords: FxHashMap::default(),
            endless_loops: FxHashSet::default(),
            spliced_type_quotes: FxHashSet::default(),
            proxies: Vec::new(),
            captured_fields: FxHashMap::default(),
            captured_params: FxHashMap::default(),
            secondary_params: FxHashMap::default(),
            context_results: FxHashMap::default(),
            trait_methods: FxHashMap::default(),
            trait_forwards: FxHashMap::default(),
            local_classes: FxHashMap::default(),
            reowned: FxHashMap::default(),
            local_names: FxHashMap::default(),
            lifted_owners: FxHashMap::default(),
            lifted_objects: FxHashSet::default(),
            explicit_casts: FxHashSet::default(),
            null_casts: FxHashSet::default(),
            boxed_types: FxHashSet::default(),
            static_selects: FxHashSet::default(),
            static_qualifiers: FxHashSet::default(),
            mixed_in: FxHashSet::default(),
            mixed_from: FxHashMap::default(),
            specialized: FxHashSet::default(),
            moved_to_specialized: FxHashSet::default(),
            owners_before_constructors: FxHashMap::default(),
            super_args: FxHashMap::default(),
            mixed_in_lazy_names: FxHashMap::default(),
            forwarded: FxHashMap::default(),
            jdk_forwarded: FxHashMap::default(),
            js_class_fields: FxHashMap::default(),
            js_name_symbols: FxHashMap::default(),
            js_name_strings: FxHashMap::default(),
            getter_rhs: FxHashMap::default(),
            uncached_givens: Vec::new(),
            outers: FxHashMap::default(),
            outer_accessors: FxHashMap::default(),
            accessorless_outers: FxHashMap::default(),
            coords: FxHashMap::default(),
            export_diags: None,
            narrowed: FxHashMap::default(),
            narrowed_reads: FxHashMap::default(),
            class_files: FxHashMap::default(),
            file_starts: Vec::new(),
            lifted_from: FxHashMap::default(),
            unexpanded: FxHashMap::default(),
            implicit_qualifiers: FxHashSet::default(),
            dropped_operands: FxHashSet::default(),
            by_name_closures: FxHashSet::default(),
            moved_from: FxHashMap::default(),
            lifted_to: FxHashMap::default(),
            super_accessors: FxHashMap::default(),
            inlined_spans: FxHashMap::default(),
            own_spans: FxHashMap::default(),
            foreign_spans: FxHashMap::default(),
            inlined_at: FxHashMap::default(),
            inlined_blocks: FxHashSet::default(),
            impure_modules: FxHashSet::default(),
            erasure_owner: None,
            evaluated_once: Vec::new(),
            was_named_args: FxHashSet::default(),
            in_match_values: FxHashSet::default(),
            non_erased: FxHashMap::default(),
            tail_vars: FxHashMap::default(),
            tail_locals: FxHashSet::default(),
            moved_classes: Vec::new(),
            package_layouts: Vec::new(),
            explicit_nulls: false,
            force_forwarders: true,
            check_trees: false,
            compact_annotations: Vec::new(),
            capture_checked: Vec::new(),
            backend: Backend::Native,
            warnings: Diagnostics::default(),
        })
    }

    /// Whether `while` loop `t` has no condition (dotty's `WhileDo(EmptyTree, _)`).
    pub fn is_endless_loop(&self, t: TNodeId) -> bool {
        self.endless_loops.contains(&t)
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
        let name = self.local_names.get(&c).unwrap_or(&self.u.symbol(c).name);
        name.starts_with(names::nme::ANON_CLASS)
    }

    /// Whether class `c` is an object's class, also once lifted out of a method.
    pub fn is_object_class(&self, c: SymbolId) -> bool {
        let lifted = self.local_names.get(&c).is_some_and(|n| tasty::module_name(n).is_some());
        self.u.is_module_class(c) || lifted && self.u.symbol(c).flags.has(tasty::tags::FINAL)
    }

    /// Whether `p` is a parameter of a lifted local class's constructor taking a captured value.
    pub fn is_captured_param(&self, p: SymbolId) -> bool {
        self.captured_params.values().chain(self.secondary_params.values()).any(|&q| q == p)
    }

    /// Counts the parameters of constructor `ctor` of a lifted local class taking captured values.
    pub fn captured_param_count(&self, ctor: SymbolId) -> usize {
        let params = self.captured_params.values().chain(self.secondary_params.values());
        params.filter(|&&p| self.u.symbol(p).owner == Some(ctor)).count()
    }

    /// Whether `m` is the accessor of the outer instance `ExplicitOuter` made.
    pub fn is_outer_accessor(&self, m: SymbolId) -> bool {
        self.outer_accessors.values().any(|&a| a == m)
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
        self.explicit_nulls
    }

    /// The lazy value of a class whose `$lzyINIT` method is `init`.
    pub fn lazy_accessor_of(&self, init: SymbolId) -> Option<SymbolId> {
        self.lazy_members.iter().find(|(_, m)| m.init == init).map(|(&a, _)| a)
    }

    /// Whether `t` was inlined from another source and given the span of the inline call.
    pub fn is_from_other_source(&self, t: TNodeId) -> bool {
        self.own_spans.contains_key(&t)
    }

    /// Gives the accessor of local lazy value or object `v`, or of the one whose `$lzyINIT`
    /// method `v` is, if it is one.
    pub fn local_lazy_accessor(&self, v: SymbolId) -> Option<SymbolId> {
        self.local_lazies.get(&v).copied()
    }

    /// Whether local `v` holds a local lazy value, a variable in dotty's trees.
    pub fn is_local_lazy_holder(&self, v: SymbolId) -> bool {
        self.local_lazy_holders.contains_key(&v)
    }

    /// Whether `LambdaLift` lifted method `m` out of a term.
    pub fn is_lifted(&self, m: SymbolId) -> bool {
        self.lifted_from.contains_key(&m)
    }

    /// Determines the owner `s` was defined in: the object class of a static member `MoveStatics`
    /// moved, else its owner (dotty's `initial.owner`).
    pub fn initial_owner(&self, s: SymbolId) -> Option<SymbolId> {
        self.moved_from.get(&s).copied().or(self.u.symbol(s).owner)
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
        self.foreign_spans.get(&t).copied()
    }

    /// The owner of `s`, of a lifted local class or a definition in a moved method body the one
    /// before (dotty's `originalOwner`).
    pub fn original_owner(&self, s: SymbolId) -> Option<SymbolId> {
        let before = self.local_classes.get(&s).or_else(|| self.reowned.get(&s));
        before.copied().or(self.u.symbol(s).owner)
    }

    /// Gives the class `LambdaLift` lifted local class `c` into (dotty's owner after
    /// `LambdaLift`), if it lifted it.
    pub fn lifted_owner(&self, c: SymbolId) -> Option<SymbolId> {
        self.lifted_owners.get(&c).copied()
    }

    /// Gives the constructor whose super call argument `$superArg$` method `m` holds, if it is one.
    pub fn super_arg_constructor(&self, m: SymbolId) -> Option<SymbolId> {
        self.super_args.get(&m).copied()
    }

    /// Whether `apply` method `m` had its body moved to a specialized `apply$mc…$sp`.
    pub fn is_moved_to_specialized(&self, m: SymbolId) -> bool {
        self.moved_to_specialized.contains(&m)
    }

    /// Gives the owner `s` had before it became a local of a constructor, as a `private val` only
    /// its constructor reads and the classes its initializer defines (dotty's `originalOwner`).
    pub fn owner_before_constructors(&self, s: SymbolId) -> Option<SymbolId> {
        self.owners_before_constructors.get(&s).copied()
    }

    /// The method local function `f` became when `LambdaLift` lifted it, else `f`.
    pub fn lifted_method(&self, f: SymbolId) -> SymbolId {
        self.lifted_to.get(&f).copied().unwrap_or(f)
    }

    /// Determines the part after the `$$` of the expanded name of member `s`, a private member
    /// made public or an outer accessor: `$outer` of `p$O$$$$outer` (dotty's `unexpandedName`).
    pub fn unexpanded_name(&self, s: SymbolId) -> Option<&str> {
        self.unexpanded.get(&s).map(String::as_str)
    }

    /// The trait member that mixin accessor or forwarder `m` copies or calls.
    pub fn mixed_in_from(&self, m: SymbolId) -> Option<SymbolId> {
        self.mixed_from.get(&m).or_else(|| self.forwarded.get(&m)).copied()
    }

    /// The JDK trait method that forwarder `m` calls.
    pub fn jdk_forwarded_from(&self, m: SymbolId) -> Option<SymbolId> {
        self.jdk_forwarded.get(&m).copied()
    }

    /// Determines the member whose annotations `m` carries: the trait member of a mixin accessor
    /// or forwarder (dotty's `mkForwarderSym`), the method of an extension method
    /// (`ExtensionMethods`), else `m`.
    pub fn annotations_holder(&self, m: SymbolId) -> SymbolId {
        let extended = || self.extensions.iter().find(|&(_, &e)| e == m).map(|(&from, _)| from);
        self.mixed_in_from(m).or_else(extended).unwrap_or(m)
    }

    /// Whether `m` is the method of a closure a bridge returns (dotty's `Bridges.etaExpand`).
    pub fn is_bridge_closure(&self, m: SymbolId) -> bool {
        let mut from = self.lifted_from.get(&m);
        while let Some(f) = from {
            if self.bridges.contains(f) {
                return true;
            }
            from = self.lifted_from.get(f);
        }
        false
    }

    /// The type of `m` before its context closures became parameter clauses, if they did.
    pub fn unflattened_info(&self, m: SymbolId) -> Option<tasty::TypeId> {
        self.context_results.get(&m).map(|&(t, _)| t)
    }

    /// Whether `m` is an accessor `Mixin` made for a trait value, not a forwarder.
    pub fn is_mixin_accessor(&self, m: SymbolId) -> bool {
        self.mixed_from.contains_key(&m)
    }

    /// The name of `s`, of a lifted local class the one before lifting.
    pub fn original_name(&self, s: SymbolId) -> &str {
        self.local_names.get(&s).unwrap_or(&self.u.symbol(s).name)
    }

    /// Whether `field` holds a thread-safe lazy value of a class.
    pub fn is_thread_safe_lazy_field(&self, field: SymbolId) -> bool {
        self.thread_safe_lazy_fields.contains(&field)
    }

    /// The getter `Memoize` made field `field` for, or the accessor of the lazy value it holds.
    pub fn field_getter(&self, field: SymbolId) -> Option<SymbolId> {
        let getter = self.fields.get(&field).copied().filter(|&g| g != field);
        getter.or_else(|| self.lazy_field_accessors.get(&field).copied())
    }

    /// The field holding the lazy value of accessor `accessor`.
    pub fn lazy_field(&self, accessor: SymbolId) -> Option<SymbolId> {
        self.lazy_members.get(&accessor).map(|m| m.field)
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
        flag || self.lazy_field_accessors.contains_key(&s)
    }

    /// Whether erasure typed the branches of conditional or `try` `t` against a reference, its
    /// type's value class then boxed.
    pub fn has_boxed_type(&self, t: TNodeId) -> bool {
        self.boxed_types.contains(&t)
    }
}
