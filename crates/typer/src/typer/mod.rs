// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Typing untyped trees into `tpd` trees (dotty's `Typer`): the dispatch over tree classes.

mod access;
mod accessible;
mod adapt;
mod adapt_by_result;
mod ahead;
mod alias_projections;
mod and_members;
mod and_or_types;
mod and_type_members;
mod annotated;
mod anon_classes;
mod application_checks;
mod applied_constructor_types;
mod applied_type_bounds;
mod applied_type_checks;
mod apply;
mod apply_insertion;
pub use tasty::approx;
mod array_selects;
mod ascriptions;
mod assign;
mod auto_apply;
pub(crate) mod avoid;
mod avoid_captures;
mod avoid_wildcards;
mod base_completion;
mod bean_properties;
mod by_name_repeated;
mod call_types;
mod callee_types;
mod cannot_be_accessed;
pub(crate) mod capture_types;
mod captured_paths;
mod case_companion;
mod case_lambdas;
mod cb_companions;
mod checked_unsupplied;
mod child_annotations;
mod clashing_synthetics;
mod class_members;
mod class_name_clashes;
mod class_parent;
mod class_seen_types;
mod classes;
mod classes_on_self;
mod closure_params;
mod closure_trees;
mod closures;
mod completion_diags;
mod const_fold;
pub(crate) mod const_ops;
mod constants;
mod constructor_params;
pub(crate) mod constructor_proxies;
mod constructors;
mod context_applications;
mod context_bounds;
mod context_functions;
mod control;
mod default_args;
mod default_getter_companions;
mod default_params;
mod deferred_errors;
mod deferred_givens;
mod define_further;
mod defs;
mod dependent_args;
mod dependent_function_types;
mod dependent_functions;
mod dependent_matches;
pub(crate) mod dependent_params;
mod dependent_results;
mod derived_types;
mod deriving;
pub(crate) mod deskolemize;
pub(crate) mod did_you_mean;
mod dispatch;
mod duplicate_binds;
mod dynamic;
mod enclosing;
mod enum_case_refs;
mod enum_cases;
mod enum_refs;
mod equality;
mod erased_function_types;
pub(crate) mod errors;
mod escaping;
mod eta;
mod eta_qualifier;
mod exhausted_budgets;
mod experimental;
mod export_closures;
mod export_trees;
mod extension_alternatives;
mod extension_calls;
mod extension_setters;
mod extractor_members;
mod failing_candidates;
mod false_deps;
mod features;
mod find_ref;
mod format_views;
mod forward_refs;
mod found_text;
mod full_refs;
mod function_parts;
mod function_types;
mod gadt;
mod gadt_cases;
mod gadt_cast;
mod gadt_full_bounds;
mod gadt_register;
mod generic_arrays;
mod harden_unions;
mod harmonize;
mod ident_hint;
mod idents;
mod implicit_suppliers;
mod implicits;
mod import_alternatives;
mod import_paths;
mod import_selectors;
mod import_tree;
mod imported_proxies;
mod imports;
mod improved_instances;
mod infer;
mod inferred_type_checks;
mod infix_tuples;
mod inline_accessors;
mod inline_host;
mod inline_refs;
mod inlined_access;
mod interpolate;
mod irrefutable;
mod java_classes;
mod java_enums;
mod java_members;
mod java_objects;
mod java_source_bounds;
mod jdk_members;
mod js_internal_annotations;
mod kept_trees;
mod late_views;
mod legal_paths;
mod lift;
mod linter;
mod literals;
mod match_trace;
mod match_type_captures;
mod match_type_members;
mod match_type_trees;
mod matchable_cast;
mod matches;
mod maximize;
mod member_hiding;
mod member_hint;
mod member_matching;
mod members;
mod migrations;
mod mismatch_args;
mod mismatch_context;
mod mismatch_text;
mod mismatch_views;
mod missing_types;
mod named_args;
mod named_tuple_from;
mod named_tuple_patterns;
mod named_tuple_trees;
mod named_tuple_types;
mod named_tuples;
mod named_type_args;
mod names;
mod narrowing;
mod new_abstract_type;
mod new_type_args;
mod no_inits;
mod non_method_apply;
mod not_a_member;
mod not_found;
mod nullable_selectors;
pub(crate) mod nullables;
mod op_assign;
mod opaque_paths;
mod overloads;
mod overrides;
mod package_members;
mod param_bounds;
mod param_kinds;
mod param_substitution;
mod param_vars;
mod parent_conflicts;
mod parent_param_refs;
mod parent_prefixes;
mod parent_refinements;
mod parent_selves;
mod parent_trees;
mod parents;
mod paths;
mod pattern_alternatives;
mod pattern_bounds;
mod pattern_tpts;
pub(crate) mod patterns;
mod plain_trees;
mod poly_context_bounds;
mod poly_function_checks;
mod poly_function_values;
mod poly_functions;
mod protos;
mod pure_applies;
mod purity;
mod purity_warnings;
mod qual_skolems;
mod qualifies;
mod quote_inferred;
mod quote_pattern_checks;
mod quote_patterns;
mod quote_tags;
mod quote_type_bindings;
mod reachability;
mod refined_lookups;
mod refined_method_params;
mod refined_projections;
mod refined_types;
mod refined_vars;
mod refinement_members;
mod refinement_scope;
mod refl_supplier;
mod refusal;
mod reordered_args;
mod repeated;
mod report;
mod right_assoc;
mod sam_closures;
mod sam_method_values;
mod sam_parents;
mod sams;
mod scala2_macros;
mod scope_bindings;
pub(crate) mod seen_from;
mod select;
mod selectable_fields;
mod selected_vars;
mod selves;
mod sequence_args;
mod settle;
pub(crate) mod settled_params;
mod shown_prefix;
mod shown_types;
mod signature_polymorphic;
pub(crate) mod simplify;
mod small_tuples;
mod source_splices;
mod splice_patterns;
mod spliced_args;
mod spreads;
pub(crate) mod stability;
mod stage_levels;
mod stats;
mod structural;
mod structural_calls;
mod summon_from;
mod supers;
mod synthetic_parents;
mod tasty_call_ctxs;
mod testable_types;
mod this;
mod this_calls;
mod this_constr_calls;
mod throws_types;
mod top_level_annotations;
mod tracked_params;
mod trait_params;
mod transparent;
mod transparent_traits;
mod tries;
mod try_capabilities;
mod try_handlers;
mod tuple_xxl;
mod tupled_cases;
mod tupling_maps;
mod type_applications;
pub(crate) mod type_apply;
mod type_arg_bounds;
mod type_args;
mod type_args_determinable;
mod type_arity;
mod type_checks;
mod type_defs;
mod type_lambdas;
mod type_member_completion;
mod type_mismatch;
mod type_ops;
mod type_prefix;
mod type_reductions;
mod type_refinements;
mod type_tests;
mod type_trees;
mod type_var_apply;
mod unapply;
mod unapply_args;
mod unchecked_tests;
pub(crate) mod unique_names;
mod unknown_params;
mod unrelated_tests;
mod unresolved_terms;
mod unsafe_nulls;
mod unsupplied_implicits;
mod untupled;
mod valid_infix;
mod varargs;
mod variance_check;
pub(crate) mod variance_ops;
mod variances;
mod variant_pattern_args;
mod widen_inferred;
mod widen_union;
mod widening;
mod wild_approx;
mod wildcard_aliases;
mod wildcard_members;
mod wildcard_param_bounds;
mod wildcard_result;
mod zonk;
mod zonk_trees;

use crate::ctx::{Ctx, LevelId, Levels};
use crate::defn::Defn;
use crate::special::entered;
use crate::symbols::Syms;
use crate::tpd::{TNodeId, Tpd};
use ::names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{Ast, NodeId, Span};
use syntax::config::{Config, Features, Lints, SourceVersion};
use syntax::diag::Diagnostics;
use syntax::names::{FreshNames, Names};
use tasty::{Kind, SymbolId, Universe};

pub use const_ops::{fold_binop, fold_unop};
pub use features::source_versions;
pub use implicits::{AMBIGUOUS, NOT_FOUND};
pub use inline_accessors::RETAINED_BODY;
pub use protos::Pt;
pub use refusal::{Recorded, Refusal};
pub use simplify::fully_simplified;
pub use transparent::InlineDef;
pub use widen_inferred::Widen;

pub struct Typer<'a> {
    pub u: &'a mut Universe,
    pub ast: &'a mut Ast,
    /// The root tree of the unit.
    pub unit: NodeId,
    pub names: &'a mut Names,
    /// The counters of the unit's fresh names, shared with the desugaring.
    pub fresh: &'a mut FreshNames,
    pub defn: Defn,
    pub tpd: Tpd,
    pub levels: Levels,
    pub syms: Syms,
    pub diags: Diagnostics,
    /// The diagnostics completions reported.
    pub completion_diags: Vec<syntax::diag::Diagnostic>,
    /// The first construct outside the subset of each completion that met one, and where.
    pub completion_refusals: Vec<(Span, String)>,
    /// The warnings dotty reports after the typer, in erasure.
    pub erasure_diags: Diagnostics,
    /// The selector type of the match on an `@unchecked` selector whose cases are being typed,
    /// none outside such a match.
    pub unchecked_selector: Option<tasty::TypeId>,
    /// The typed pattern a bind `x @ (p: T)` or `x: T` binds and the start of the bind, where
    /// the pattern's type test is reported.
    pub typed_pattern_start: Option<(NodeId, syntax::source::Offset)>,
    /// The language features the options and the unit's language imports enable.
    pub features: Features,
    /// `-Yexplicit-nulls`.
    pub explicit_nulls: bool,
    /// `Config::max_inlines`.
    pub max_inlines: u32,
    pub nullables: nullables::Nullables,
    /// The setting that makes the top-level definitions experimental (`Config::experimental`).
    pub experimental: Option<&'static str>,
    /// The `-W` lints the options enable.
    pub lints: Lints,
    /// Whether `$` in a definition's name is warned about (source 3.9 and later).
    pub dollar_names_warned: bool,
    /// Whether the unit behaves as the Scala 2 library (`language.\`2.13\``).
    pub scala2: bool,
    /// The source version of the file being typed.
    pub source_version: SourceVersion,
    /// `Config::interactive`.
    pub interactive: bool,
    /// Trees typed while completing a symbol, by the owner they were typed in, taken when typing
    /// reaches them.
    pub ahead: FxHashMap<NodeId, Vec<(SymbolId, TNodeId)>>,
    /// The typed type tree of each typed pattern's type tree, which a pattern definition's
    /// variable shares (dotty's `makePatDef`).
    pub pattern_tpts: FxHashMap<NodeId, TNodeId>,
    /// The first typed type tree of each value definition's type tree, which the other variables
    /// of `val x, y: T` share (dotty's `TypedAhead`).
    pub val_tpts: FxHashMap<NodeId, TNodeId>,
    /// The first typed right-hand side of each value definition of inferred type by its source
    /// range, which the other variables of `val x, y = e` share.
    pub val_rhss: FxHashMap<(u32, u32), TNodeId>,
    /// The first typed tree of each untyped tree marked `TYPED_IN_PLACE`.
    pub typed_in_place: FxHashMap<NodeId, TNodeId>,
    /// The bodies of the quotes typed outside quotes since the last unit's were taken.
    pub quote_bodies: Vec<TNodeId>,
    /// Untyped trees that stand for typed ones (dotty's `TypedSplice`).
    pub splices: FxHashMap<NodeId, TNodeId>,
    /// The owners of spliced trees, which their definitions leave when spliced (`TypedSplice.owner`).
    pub splice_owners: FxHashMap<NodeId, SymbolId>,
    /// The spliced receivers of extension method calls (`TypedSplice.isExtensionReceiver`).
    pub extension_receivers: rustc_hash::FxHashSet<NodeId>,
    /// Identifiers made for one of several imported extension methods, with what each refers to
    /// (dotty's `TypedSplice(ref(alt))` in `tryExtension`).
    pub preset_refs: FxHashMap<NodeId, idents::Found>,
    /// The term member each qualifier being typed is selected for, and what is expected of the
    /// member (dotty's `SelectionProto`).
    pub selected_members: FxHashMap<NodeId, (syntax::names::Name, Pt)>,
    /// The selections whose qualifier view is tried after their call fails.
    pub late_views: late_views::LateViews,
    /// The qualifiers being typed for a call of their member, innermost last.
    pub selection_protos: Vec<implicits::SelectionProto>,
    /// The `new`s not checked as instantiations: those of parent calls and of applied constructor
    /// types (dotty's `noCheckNews`).
    pub unchecked_news: rustc_hash::FxHashSet<NodeId>,
    /// The `new`s of annotations, which may create a Java annotation, each with its annotation.
    pub annotation_news: FxHashMap<NodeId, NodeId>,
    /// The `new`s within Java annotations, which are not checked (dotty's
    /// `PostTyper.inJavaAnnot`).
    pub java_annotation_news: rustc_hash::FxHashSet<NodeId>,
    /// The traits whose class parent was taken as `Object` while their parents were completed.
    pub object_parents_assumed: Vec<SymbolId>,
    /// The imports of the unit, root imports first, by `Level::Import` index.
    pub imports: Vec<imports::ImportEntry>,
    /// While an import path is typed, the classes of the objects on it, completed after it.
    pub import_path_objects: Option<Vec<SymbolId>>,
    /// While an import path is typed, the level of the context it is typed in.
    pub import_path_level: Option<crate::ctx::LevelId>,
    /// How many classes of objects are being completed with the values of the objects.
    pub object_classes_completing: u32,
    /// The level of the constructor body each context of `this(...)` arguments was made from.
    pub this_call_bodies: FxHashMap<LevelId, LevelId>,
    /// The level each import tree opens.
    pub import_levels: FxHashMap<NodeId, LevelId>,
    /// The level of each nested package clause, whose statements are indexed with the enclosing ones.
    pub package_levels: FxHashMap<NodeId, LevelId>,
    /// The bounds and instances of the type variables.
    pub constraint: crate::constraint::Constraint,
    /// Type variables numbered below this are not instantiated before implicit searches (dotty's
    /// `locked`).
    pub locked_vars: usize,
    /// The implicit searches in progress, their by-name implicits and tries.
    pub history: implicits::History,
    /// The argument lists of the applications being typed.
    pub protos: Vec<protos::FunProto>,
    /// The type argument lists of the type applications being typed.
    pub poly_protos: Vec<protos::PolyProto>,
    /// The alternatives being resolved with their type parameters instantiated, and the types, in
    /// scope while the resolution of `f[Int]` runs.
    pub mapped_targs: Option<(Vec<SymbolId>, Vec<tasty::TypeId>)>,
    /// The copies of alternatives resolved by a later clause: the original and how many clauses
    /// the copy skips.
    pub mapped_alts: FxHashMap<SymbolId, (SymbolId, usize)>,
    /// The first construct outside the subset, and where.
    pub unsupported: Option<Recorded>,
    /// The first construct outside the subset of the latest implicit attempt undone for it.
    pub undone_unsupported: Option<String>,
    /// The code of `typeChecks` being typed, and the number of diagnostics at its first construct
    /// outside the subset.
    pub checked_code: Option<(NodeId, Option<usize>)>,
    /// The errors inline expansions and checks with dotty's messages reported, with their spans.
    pub expansion_errors: Vec<(Span, String)>,
    /// How many constructs outside the subset were reported.
    reports: u32,
    /// If set, the refusals of checks dotty makes in `RefChecks`, which wait for `PrepJSInterop`.
    pub late_refusals: Option<Vec<(Span, String)>>,
    /// `method_info`'s results in universe generation `.0`.
    method_infos: (u64, FxHashMap<tasty::TypeId, Option<tasty::TypeId>>),
    /// What a completion request records while typing.
    pub probe: Option<crate::completion::Probe>,
    /// The definitions of the unit's inline methods.
    pub inline_defs: FxHashMap<SymbolId, InlineDef>,
    /// The context of each call of an inline method outside one.
    pub inline_ctxs: FxHashMap<TNodeId, Ctx>,
    /// The context of each sequence literal with spreads.
    pub spread_ctxs: FxHashMap<TNodeId, Ctx>,
    /// The private variables assigned other than through their owner's `this` (dotty's
    /// `AssignedNonLocally`).
    pub assigned_non_locally: FxHashSet<SymbolId>,
    /// The variances of the parameters of each alias's type lambda, once asked for; all +1 while
    /// they are computed.
    pub alias_variances: FxHashMap<tasty::Binder, Vec<i8>>,
    pub accessors: inline_accessors::Accessors,
    /// The implicit members of the unit's package objects in each package, once asked for.
    pub package_implicits: FxHashMap<SymbolId, Vec<(SymbolId, SymbolId)>>,
    /// The implicits each import makes visible, by import index, once seen from classes whose
    /// completion has ended (dotty's `ImportInfo.importedImplicits`).
    pub imported_implicits: FxHashMap<usize, Vec<(implicits::candidates::Candidate, String)>>,
    /// Whether conversion method `.0` cannot take an argument of type `.1` by their classes, once
    /// asked for (dotty's `eligibleCache` of a view).
    pub view_params: FxHashMap<(SymbolId, tasty::TypeId), bool>,
    /// Which implicits cannot fit expected types, once asked for, by what `cannot_fit` reads.
    pub fit_memos: implicits::FitMemos,
    /// The forwarders of each export clause in a class body.
    pub exports: FxHashMap<NodeId, crate::namer::exports::Exported>,
    pub derivations: deriving::Derivations,
    /// The types typed patterns bind whose bounds the selector gave.
    pub known_pattern_types: FxHashSet<SymbolId>,
    /// The type parameters the cases being typed narrow.
    pub gadt: gadt_cases::Gadt,
    /// The errors of the type arguments outside their bounds of type applications, reported
    /// after typing.
    pub out_of_bounds: type_arg_bounds::OutOfBounds,
    /// The pending dynamic calls, by their placeholder trees.
    pub dynamic_calls: FxHashMap<TNodeId, dynamic::DynamicCall>,
    /// The selections written in the source that the `qual.selectDynamic` and like selections of
    /// dynamic calls stand for, by the latter.
    pub dynamic_origins: FxHashMap<NodeId, NodeId>,
    /// The selections of structural methods not rewritten to `applyDynamic` calls yet.
    pub structural_selects: FxHashSet<TNodeId>,
    /// The ascriptions inserted for a conformance through opaque types lifted to `this`.
    pub opaque_ascriptions: FxHashSet<TNodeId>,
    /// The left-hand side of the assignment being typed.
    pub dynamic_lhs: Option<NodeId>,
    /// The functions of polymorphic function values, whose results may refer to their
    /// parameters, with the binder and parameter names of an expected `apply` whose result does.
    pub poly_closures: FxHashMap<NodeId, Option<(tasty::Binder, Vec<tasty::NameId>)>>,
    /// The parameters of context closures named after an expected `apply`'s, not in scope, with
    /// their unique numbers.
    pub hidden_params: FxHashMap<NodeId, u32>,
    /// The override checks of the classes with macro annotations, which check for unimplemented
    /// members once the annotations expanded.
    pub macro_annotated: Vec<overrides::OverrideChecks>,
    /// The override checks of the classes typed so far, whose check of members overriding `val`
    /// parameters waits until the superclass parameters each class passes on are known.
    pub val_param_checks: Vec<overrides::OverrideChecks>,
    /// The errors of dotty's `RefChecks`, a class not conforming to a parent's self type or a
    /// member overriding a final one, reported after typing if it reported none.
    pub refchecks_errors: Vec<(Span, syntax::diag::Message)>,
    /// The errors of dotty's `PostTyper`, a `new` of an abstract class, a trait or an abstract
    /// type, reported after typing if it reported none.
    pub post_typer_errors: Vec<(Span, syntax::diag::Message)>,
    /// The quote pattern being typed.
    pub quote_pattern: Option<quote_patterns::QuotePatternScope>,
    /// The mirrors of classes synthesized, which sbt's Zinc learns as dependencies.
    pub mirrors: Vec<crate::sbt::MirrorUse>,
    /// How many `typed` calls are in progress, one inside another.
    depth: u32,
    /// The offset each source file of the unit starts at, after the first, which starts at 0.
    pub file_starts: Vec<syntax::source::Offset>,
    /// The settings of each source file of a unit of several, none for a unit of one.
    pub file_cfgs: Vec<Config>,
    /// The path of each source file of the unit, if known.
    pub file_names: Vec<String>,
    /// The source files of the unit, each at its offset among the sources, if known.
    pub sources: Vec<(syntax::source::SourceFile, syntax::source::Offset)>,
    /// The well-known symbols a definition of the unit replaces, not yet defined.
    pub replaced_well_known: Vec<SymbolId>,
    /// The well-known symbols a definition of the unit replaced.
    pub replaced_by: Vec<SymbolId>,
    /// The index of the source file whose settings are in use.
    pub file: usize,
    /// What runs macro implementations; without it, macro calls are refused.
    pub macros: Option<&'a mut dyn crate::inlining::Macros>,
}

/// How many `typed` calls may be in progress at once.
const MAX_DEPTH: u32 = 400;

/// Determines the rules that match match type cases in code of source version `v`.
pub fn match_type_rules(v: SourceVersion) -> tasty::MatchTypeRules {
    match v.legacy_match_types() {
        true => tasty::MatchTypeRules::Legacy,
        false => tasty::MatchTypeRules::Spec,
    }
}

/// Refuses source version `3.0-migration`, which types as Scala 2 does (dotty's `migrateTo3`),
/// and `-rewrite` with a migrating source version, under which dotty patches the source where
/// it would warn (`report.errorOrMigrationWarning`).
pub fn check_source_version(cfg: &Config) -> Result<(), String> {
    match (cfg.source_version.migrate_to_3(), cfg.rewrite && cfg.source_version.migrating) {
        (true, _) => Err("source version 3.0-migration".into()),
        (_, true) => Err("-rewrite with a migrating source version".into()),
        _ => Ok(()),
    }
}

impl<'a> Typer<'a> {
    pub fn new(
        u: &'a mut Universe,
        (ast, unit): (&'a mut Ast, NodeId),
        (names, fresh): (&'a mut Names, &'a mut FreshNames),
        cfg: Config,
        syms: &mut Syms,
    ) -> Result<Self, String> {
        let v = cfg.source_version;
        check_source_version(&cfg)?;
        let defn = u.enter_library_defn()?;
        u.reductions_exhausted = false;
        u.erasure_exhausted = false;
        u.alias_depth = 0;
        u.aliases_exhausted = false;
        u.subtypes_exhausted = false;
        u.match_type_rules = match_type_rules(v);
        u.distributes_and = v.enables_distribute_and();
        u.keeps_captures = cfg.features.capture_checking();
        let mut syms = std::mem::take(syms);
        let ops = u.package(nme::OPS_PACKAGE);
        syms.throw_method = syms.throw_method.or_else(|| entered(u, ops?, nme::THROW, Kind::Def));
        syms.repeated_class =
            syms.repeated_class.or_else(|| entered(u, defn.scala, nme::REPEATED_PARAM_CLASS, Kind::Class));
        let mut typer = Typer {
            u,
            ast,
            unit,
            names,
            fresh,
            defn,
            tpd: Tpd::default(),
            levels: Levels::default(),
            syms,
            diags: Diagnostics::default(),
            completion_diags: Vec::new(),
            completion_refusals: Vec::new(),
            erasure_diags: Diagnostics::default(),
            unchecked_selector: None,
            typed_pattern_start: None,
            features: cfg.features,
            explicit_nulls: cfg.explicit_nulls,
            max_inlines: cfg.max_inlines,
            nullables: Default::default(),
            experimental: cfg.experimental,
            lints: cfg.warnings.lints,
            dollar_names_warned: v.is_at_least(SourceVersion::V3_9),
            scala2: v.is_scala2(),
            source_version: v,
            interactive: cfg.interactive,
            ahead: FxHashMap::default(),
            pattern_tpts: FxHashMap::default(),
            val_tpts: FxHashMap::default(),
            val_rhss: FxHashMap::default(),
            typed_in_place: FxHashMap::default(),
            quote_bodies: Vec::new(),
            splices: FxHashMap::default(),
            splice_owners: FxHashMap::default(),
            extension_receivers: Default::default(),
            preset_refs: FxHashMap::default(),
            selected_members: FxHashMap::default(),
            late_views: Default::default(),
            selection_protos: Vec::new(),
            unchecked_news: Default::default(),
            annotation_news: Default::default(),
            java_annotation_news: Default::default(),
            object_parents_assumed: Vec::new(),
            imports: Vec::new(),
            import_path_objects: None,
            import_path_level: None,
            object_classes_completing: 0,
            this_call_bodies: FxHashMap::default(),
            import_levels: FxHashMap::default(),
            package_levels: FxHashMap::default(),
            constraint: Default::default(),
            locked_vars: 0,
            history: Default::default(),
            protos: Vec::new(),
            poly_protos: Vec::new(),
            mapped_targs: None,
            mapped_alts: FxHashMap::default(),
            unsupported: None,
            undone_unsupported: None,
            checked_code: None,
            expansion_errors: Vec::new(),
            reports: 0,
            late_refusals: None,
            method_infos: Default::default(),
            probe: None,
            inline_defs: FxHashMap::default(),
            inline_ctxs: FxHashMap::default(),
            spread_ctxs: FxHashMap::default(),
            assigned_non_locally: FxHashSet::default(),
            alias_variances: FxHashMap::default(),
            accessors: Default::default(),
            package_implicits: FxHashMap::default(),
            imported_implicits: FxHashMap::default(),
            view_params: FxHashMap::default(),
            fit_memos: Default::default(),
            exports: FxHashMap::default(),
            derivations: Default::default(),
            known_pattern_types: FxHashSet::default(),
            gadt: Default::default(),
            out_of_bounds: Default::default(),
            dynamic_calls: FxHashMap::default(),
            dynamic_origins: FxHashMap::default(),
            structural_selects: FxHashSet::default(),
            opaque_ascriptions: FxHashSet::default(),
            dynamic_lhs: None,
            poly_closures: FxHashMap::default(),
            hidden_params: FxHashMap::default(),
            macro_annotated: Vec::new(),
            val_param_checks: Vec::new(),
            refchecks_errors: Vec::new(),
            post_typer_errors: Vec::new(),
            quote_pattern: None,
            mirrors: Vec::new(),
            depth: 0,
            file_starts: Vec::new(),
            replaced_well_known: Vec::new(),
            replaced_by: Vec::new(),
            file_cfgs: Vec::new(),
            file_names: Vec::new(),
            sources: Vec::new(),
            file: 0,
            macros: None,
        };
        typer.enter_and_or();
        typer.u.set_comparison_owner(None);
        Ok(typer)
    }

    /// The index of the source file of the unit that `span` is in.
    pub fn file_of(&self, span: Span) -> usize {
        self.file_starts.partition_point(|&s| s <= span.in_own_source().without_inlined_call().start())
    }

    pub fn typed(&mut self, id: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        if self.depth >= MAX_DEPTH {
            return self.unsupported(id, "nesting too deep");
        }
        self.depth += 1;
        let capture = self.unadapted_capture(id);
        self.type_uniques(id);
        let outer = self.u.set_comparison_owner(Some(ctx.owner));
        let nulls = self.null_mode(ctx);
        let outer_nulls = self.u.set_null_mode(nulls);
        let outer_nesting = self.constraint.set_nesting(self.levels.nesting(ctx.level));
        let vars = self.constraint.count();
        let locked = std::mem::replace(&mut self.locked_vars, vars);
        let top_only = crate::ctx::Mode::APPLY_QUALIFIER
            .with(crate::ctx::Mode::ASSIGNMENT_LHS)
            .with(crate::ctx::Mode::SINGLETON_REF)
            .with(crate::ctx::Mode::REDUNDANT_APPLY);
        let inner = ctx.with_mode(ctx.mode.without(top_only));
        let (tree, ahead) = match self.contextual_function(id, pt, inner) {
            Some(t) => (t, false),
            None => match self.typed_ahead_tree(id, inner) {
                Some(t) => (t, true),
                None => (
                    self.splice_tree(id, inner).unwrap_or_else(|| self.typed_unadapted(id, pt, inner)),
                    false,
                ),
            },
        };
        let tree = match self.ast.tree(id) {
            syntax::ast::Tree::Ident { .. } | syntax::ast::Tree::Select { .. }
                if self.explicit_nulls && !ctx.mode.is(crate::ctx::Mode::ASSIGNMENT_LHS) =>
            {
                let select = matches!(self.ast.tree(id), syntax::ast::Tree::Select { .. });
                self.to_not_null_ref(tree, select, inner)
            }
            _ => tree,
        };
        if ahead {
            self.zonk_type(tree);
        } else {
            if let Err(what) = self.interpolate(tree, pt, vars) {
                self.unsupported(id, what);
            }
            self.settle_type(tree, inner);
        }
        let tree = self.structural_call(tree, inner);
        self.share_typed_in_place(id, tree);
        if let Some(proto) = capture {
            self.capture_unadapted((id, tree), proto);
        }
        let adapted = self.adapt(tree, pt, ctx);
        let adapted = self.structural_call(adapted, inner);
        self.locked_vars = locked;
        if let Err(what) = self.reinterpolate((tree, adapted), pt, vars) {
            self.unsupported(id, what);
        }
        self.u.set_comparison_owner(outer);
        self.u.set_null_mode(outer_nulls);
        self.constraint.set_nesting(outer_nesting);
        self.depth -= 1;
        adapted
    }
}
