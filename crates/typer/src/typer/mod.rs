// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Typing untyped trees into `tpd` trees (dotty's `Typer`): the dispatch over tree classes.

pub(crate) mod access;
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
mod applied_upper;
mod apply;
mod apply_insertion;
mod param_origins;
mod renumber_uniques;
mod repeated_arg_errors;
mod rescoped_calls;
mod result_spans;
mod retyped_arg_errors;
mod retyped_mismatches;
pub use tasty::approx;
mod agreed_names;
mod argument_members;
mod array_selects;
mod ascriptions;
mod assign;
mod auto_apply;
pub(crate) mod avoid;
mod avoid_captures;
mod avoid_wildcards;
mod base_completion;
pub(crate) mod bean_properties;
mod by_name_repeated;
mod call_types;
mod callee;
mod callee_formals;
mod callee_types;
mod cannot_be_accessed;
pub(crate) mod capture_types;
mod captured_paths;
mod case_companion;
mod case_lambdas;
mod cb_companions;
mod child_annotations;
mod clashing_synthetics;
mod class_members;
mod class_name_clashes;
mod class_parent;
mod class_seen_types;
mod classes;
mod classes_on_self;
mod closure_arity;
mod closure_params;
mod closure_trees;
mod closures;
mod completed_bases;
mod completing_reads;
mod completion_diags;
mod conflicting_bounds;
mod const_fold;
pub(crate) mod const_ops;
mod constants;
mod constraint_trials;
mod constructor_params;
pub(crate) mod constructor_proxies;
mod constructors;
mod context_applications;
mod context_bounds;
mod context_function_types;
mod context_functions;
mod control;
mod copied_sums;
mod correct_product;
mod cyclic_bounds;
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
mod derived_givens;
mod derived_types;
mod deriving;
pub(crate) mod deskolemize;
pub(crate) mod did_you_mean;
mod dispatch;
mod duplicate_binds;
mod dynamic;
mod edit_distance;
pub(crate) mod effective_constructors;
mod enclosing;
mod enum_case_refs;
mod enum_cases;
mod enum_refs;
mod equality;
mod equality_lift;
mod erased_function_types;
pub(crate) mod errors;
mod escaping;
mod eta;
mod eta_qualifier;
mod exhausted_budgets;
mod exhaustivity;
mod experimental;
mod export_closures;
mod export_trees;
mod extension_alternatives;
mod extension_calls;
mod extension_retries;
mod extension_setters;
mod extension_siblings;
mod extractor_members;
mod false_deps;
mod feature_checks;
mod features;
mod find_ref;
mod format_views;
mod forward_refs;
mod found_text;
mod full_refs;
mod fully_defined;
mod function_parts;
mod function_types;
mod gadt;
mod gadt_ahead;
mod gadt_bodies;
mod gadt_cases;
mod gadt_cast;
mod gadt_full_bounds;
mod gadt_register;
mod generic_arrays;
mod harden_unions;
mod harmonize;
mod hidden_extensions;
mod hint_names;
mod ident_hint;
mod idents;
mod ill_formed_tuples;
mod implicit_suppliers;
mod implicits;
mod import_alternatives;
mod import_paths;
mod import_renames;
mod import_selectors;
mod import_tree;
mod imported_proxies;
mod imports;
mod improved_instances;
mod infer;
mod inferred_type_checks;
mod infix_tuples;
mod inline_accessors;
mod inline_anon_classes;
mod inline_host;
mod inline_refs;
mod inlined_access;
mod inlining_ctxs;
mod inner_errors;
mod interpolate;
mod irrefutable;
mod java_children;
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
mod library_members;
mod lift;
mod lift_assigned;
mod linter;
mod literals;
mod local_class_tests;
mod looping_implicits;
mod macro_args;
mod macro_calls;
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
mod message_texts;
mod migrations;
mod mismatch_doubts;
mod mismatch_gaps;
mod mismatch_span;
mod mismatch_text;
mod mismatch_views;
mod missing_args;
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
mod no_match_warnings;
pub(crate) mod non_dependent;
mod non_method_apply;
mod not_a_member;
mod not_found;
pub(crate) mod nowarn;
mod nullable_selectors;
pub(crate) mod nullables;
mod op_assign;
mod opaque_paths;
mod open_members;
mod overloads;
mod overrides;
mod package_members;
mod param_bounds;
mod param_kinds;
mod param_substitution;
mod param_vars;
mod parent_conflicts;
mod parent_param_refs;
mod parent_refinements;
mod parent_selves;
mod parent_trees;
mod parents;
mod paths;
mod pattern_alternatives;
mod pattern_bounds;
mod pattern_state;
mod pattern_tpts;
pub(crate) mod patterns;
mod poly_context_bounds;
mod poly_evidence;
mod poly_function_checks;
mod poly_function_values;
mod poly_functions;
mod poly_params;
mod protected_paths;
mod protos;
mod proxied_class;
mod proxy_access;
mod proxy_applies;
mod pure_applies;
mod purity;
mod purity_warnings;
mod qual_skolems;
mod qualifies;
mod quote_inferred;
mod quote_pattern_checks;
mod quote_patterns;
mod quote_tags;
pub mod quote_type_bindings;
mod quote_type_definitions;
mod reachability;
mod realizable_members;
mod reassignment;
mod recorded_children;
mod refined_imports;
mod refined_lookups;
mod refined_method_params;
mod refined_projections;
mod refined_self_names;
mod refined_setters;
mod refined_types;
mod refined_vars;
mod refinement_cores;
mod refinement_members;
mod refinement_overloads;
mod refinement_scope;
mod refl_supplier;
mod refusal;
mod refusal_errors;
mod refused_values;
mod reordered_args;
mod repeated;
mod report;
mod reported_bounds;
mod right_assoc;
mod root_names;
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
mod shown_prefix;
mod shown_types;
mod signature_polymorphic;
pub(crate) mod simplify;
pub(crate) mod skolem_unions;
mod small_tuples;
pub(crate) mod source_files;
mod source_splices;
mod splice_patterns;
mod spliced_args;
mod spread_flattening;
mod spreads;
pub(crate) mod stability;
mod stage_levels;
pub(crate) mod state;
mod stats;
mod structural;
mod structural_args;
mod structural_boxes;
mod structural_calls;
mod structural_class_ofs;
mod structural_retries;
mod summon_from;
mod supers;
mod supplier_args;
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
pub mod trial;
mod tries;
mod try_capabilities;
mod try_handlers;
mod tuple_xxl;
mod tupled_cases;
mod tupling_maps;
mod type_applications;
pub(crate) mod type_apply;
mod type_arg_bounds;
mod type_arg_instantiation;
mod type_args;
mod type_args_determinable;
mod type_arity;
mod type_checks;
mod type_defs;
mod type_lambdas;
mod type_member_completion;
mod type_mismatch;
mod type_ops;
pub(crate) mod type_prefix;
mod type_reductions;
mod type_refinements;
mod type_test_checks;
mod type_tests;
mod type_trees;
mod type_var_apply;
mod typed_callees;
mod unapply;
mod unapply_args;
mod unchecked_tests;
pub(crate) mod unique_names;
mod unknown_params;
mod unrelated_tests;
mod unresolved_terms;
mod unsafe_nulls;
mod untold_results;
mod untupled;
mod update_methods;
mod valid_infix;
mod var_explanations;
mod var_uppers;
mod varargs;
mod variance_check;
pub(crate) mod variance_ops;
mod variances;
mod variant_pattern_args;
mod widen_inferred;
mod widen_union;
pub(crate) mod widening;
pub(crate) mod wild_approx;
mod wildcard_aliases;
mod wildcard_members;
mod wildcard_param_bounds;
mod wildcard_result;
mod wildcard_type_args;
mod wrong_kinds;
pub(crate) mod zonk;
mod zonk_trees;

use crate::constraint::Site;
use crate::ctx::{Ctx, Levels};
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
use tasty::{Kind, OpaqueView, SymbolId, Universe};

pub use const_ops::{fold_binop, fold_unop};
pub use constants::convert_to;
pub use features::source_versions;
pub use implicits::{AMBIGUOUS, NOT_FOUND};
pub use inline_accessors::RETAINED_BODY;
pub use protos::Pt;
pub use refusal::{Recorded, Refusal, RefusalKind};
pub use report::RefusalMark;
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
    /// The errors, diagnostics and refusals reported after typing.
    pub late: deferred_errors::LateReports,
    pub pattern: pattern_state::PatternState,
    /// The parents of the unit's anonymous and local classes, once a match on a sealed type asks.
    unnamed_children: Option<exhaustivity::unnamed_children::UnnamedChildren>,
    /// The language features the options and the unit's language imports enable.
    pub features: Features,
    /// `-Yexplicit-nulls`.
    pub explicit_nulls: bool,
    /// `Config::ignore_scala2_macros`.
    pub ignore_scala2_macros: bool,
    /// `Config::max_inlines`.
    pub max_inlines: u32,
    /// `Config::implicit_search_limit`.
    pub implicit_search_limit: u32,
    pub nullables: nullables::Nullables,
    /// The setting that makes the top-level definitions experimental (`Config::experimental`).
    pub experimental: Option<&'static str>,
    /// The `-W` lints the options enable.
    pub lints: Lints,
    /// Whether `$` in a definition's name is warned about (source 3.9 and later).
    pub dollar_names_warned: bool,
    /// The use sites a feature warning has explained the feature for, with the span of the warning
    /// (dotty's `reportNewFeatureUseSite`).
    pub feature_sites: FxHashMap<SymbolId, Span>,
    /// The ranges, `start..end`, of the expressions ascribed `Unit` (dotty's `AscribedToUnit`).
    pub unit_ascribed: FxHashSet<(syntax::source::Offset, syntax::source::Offset)>,
    /// Whether the unit behaves as the Scala 2 library (`language.\`2.13\``).
    pub scala2: bool,
    /// The source version of the file being typed.
    pub source_version: SourceVersion,
    /// `Config::interactive`.
    pub interactive: bool,
    /// The trees typed once and taken or shared where typing reaches them again.
    pub shared_trees: pattern_tpts::SharedTrees,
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
    /// The term member each qualifier being typed is selected for.
    pub selected_members: FxHashMap<NodeId, select::SelectedMember>,
    /// The constructors that `C.apply` of constructor proxies refers to (`marked_proxy_apply`).
    pub proxy_applies: FxHashMap<TNodeId, proxy_applies::ProxyApply>,
    /// Whether a lookup only asks if an extension method of a name is visible, and so completes
    /// no member to compare it with another.
    pub probing_extensions: bool,
    /// The selections whose qualifier view is tried after their call fails.
    pub late_views: late_views::LateViews,
    /// The names "did you mean" hints choose from.
    hint_names: hint_names::HintNames,
    /// The qualifiers being typed for a call of their member, innermost last.
    pub selection_protos: Vec<implicits::SelectionProto>,
    /// The `new`s of parents, applied constructor types and annotations.
    pub news: new_abstract_type::News,
    /// The classes whose class parent was found while base classes lacked their parents.
    pub provisional_superclasses: Vec<SymbolId>,
    /// The imports of the unit, root imports first, by `Level::Import` index.
    pub imports: Vec<imports::ImportEntry>,
    /// How many classes of objects are being completed with the values of the objects.
    pub object_classes_completing: u32,
    /// The levels of imports, nested packages and `this(...)` arguments, and the import path
    /// being typed.
    pub scope_levels: import_paths::ScopeLevels,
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
    /// the copy skips, `None` for a copy without default arguments.
    pub mapped_alts: FxHashMap<SymbolId, (SymbolId, Option<usize>)>,
    /// The first construct outside the subset, and where.
    pub unsupported: Option<Recorded>,
    /// The first construct outside the subset of the latest implicit attempt undone for it.
    pub undone_unsupported: Option<Recorded>,
    /// The code of `typeChecks` being typed, and the number of diagnostics at its first construct
    /// outside the subset.
    pub checked_code: Option<(NodeId, Option<usize>)>,
    /// Whether a transparent inline expansion in the code of `typeChecks` has a `summonFrom`
    /// without a `case _`.
    pub checked_summons: bool,
    /// The call of `typeChecks` whose code is being typed or expanded, empty for none.
    pub checked_call: crate::inlining::CheckedCall,
    /// The expansion around the implicit search that runs, if it is one after the typer outside the
    /// code of `typeChecks`.
    pub around_search: Option<Box<crate::inlining::AroundSearch>>,
    /// The files with a suspended macro call whose expansion could change a type the file
    /// declares: in a transparent call or a macro annotation.
    pub retyping_suspensions: Vec<usize>,
    /// How many constructs outside the subset were reported.
    reports: u32,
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
    pub variances: variance_check::Variances,
    pub accessors: inline_accessors::Accessors,
    /// The implicits found per package, import and view, and which cannot fit expected types.
    pub implicit_memos: implicits::ImplicitMemos,
    /// The forwarders of each export clause in a class body.
    pub exports: FxHashMap<NodeId, crate::namer::exports::Exported>,
    pub derivations: deriving::Derivations,
    /// The type parameters the cases being typed narrow.
    pub gadt: gadt_cases::Gadt,
    /// The errors of the type arguments outside their bounds of type applications, reported
    /// after typing.
    pub out_of_bounds: type_arg_bounds::OutOfBounds,
    /// The pending dynamic and structural selections.
    pub dynamic: dynamic::Selections,
    /// The ascriptions inserted for a conformance through opaque types lifted to `this`.
    pub opaque_ascriptions: FxHashSet<TNodeId>,
    /// The functions of polymorphic function values, whose results may refer to their
    /// parameters, with the binder and parameter names of an expected `apply` whose result does.
    pub poly_closures: FxHashMap<NodeId, Option<(tasty::Binder, Vec<tasty::NameId>)>>,
    /// The parameters of context closures named after an expected `apply`'s, not in scope, with
    /// their unique numbers.
    pub hidden_params: FxHashMap<NodeId, u32>,
    /// The positions of the parameters of the erased function types written in the source, by
    /// the binder of their `apply`.
    pub written_params: FxHashMap<tasty::Binder, Vec<Span>>,
    pub waiting_overrides: overrides::WaitingChecks,
    /// The quote pattern being typed.
    pub quote_pattern: Option<quote_patterns::QuotePatternScope>,
    /// The mirrors of classes synthesized, which sbt's Zinc learns as dependencies.
    pub mirrors: Vec<crate::sbt::MirrorUse>,
    /// How many `typed` calls are in progress, one inside another.
    depth: u32,
    /// The source files of the unit.
    pub files: source_files::SourceFiles,
    pub replaced: crate::namer::replaced_members::ReplacedWellKnown,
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
        u.budgets.clear_refusals();
        u.modes.match_type_rules = match_type_rules(v);
        u.modes.distributes_and = v.enables_distribute_and();
        u.modes.keeps_captures = cfg.features.capture_checking();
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
            late: Default::default(),
            pattern: Default::default(),
            unnamed_children: None,
            features: cfg.features,
            explicit_nulls: cfg.explicit_nulls,
            ignore_scala2_macros: cfg.ignore_scala2_macros,
            max_inlines: cfg.max_inlines,
            implicit_search_limit: cfg.implicit_search_limit,
            nullables: Default::default(),
            experimental: cfg.experimental,
            lints: cfg.warnings.lints,
            dollar_names_warned: v.is_at_least(SourceVersion::V3_9),
            feature_sites: FxHashMap::default(),
            unit_ascribed: FxHashSet::default(),
            scala2: v.is_scala2(),
            source_version: v,
            interactive: cfg.interactive,
            shared_trees: Default::default(),
            quote_bodies: Vec::new(),
            splices: FxHashMap::default(),
            splice_owners: FxHashMap::default(),
            extension_receivers: Default::default(),
            preset_refs: FxHashMap::default(),
            selected_members: FxHashMap::default(),
            proxy_applies: FxHashMap::default(),
            probing_extensions: false,
            late_views: Default::default(),
            hint_names: Default::default(),
            selection_protos: Vec::new(),
            news: Default::default(),
            provisional_superclasses: Vec::new(),
            imports: Vec::new(),
            object_classes_completing: 0,
            scope_levels: Default::default(),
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
            checked_summons: false,
            checked_call: Default::default(),
            around_search: None,
            retyping_suspensions: Vec::new(),
            reports: 0,
            method_infos: Default::default(),
            probe: None,
            inline_defs: FxHashMap::default(),
            inline_ctxs: FxHashMap::default(),
            spread_ctxs: FxHashMap::default(),
            variances: Default::default(),
            accessors: Default::default(),
            implicit_memos: Default::default(),
            exports: FxHashMap::default(),
            derivations: Default::default(),
            gadt: Default::default(),
            out_of_bounds: Default::default(),
            dynamic: Default::default(),
            opaque_ascriptions: FxHashSet::default(),
            poly_closures: FxHashMap::default(),
            hidden_params: FxHashMap::default(),
            written_params: FxHashMap::default(),
            waiting_overrides: Default::default(),
            quote_pattern: None,
            mirrors: Vec::new(),
            depth: 0,
            files: Default::default(),
            replaced: Default::default(),
            macros: None,
        };
        typer.enter_and_or();
        typer.u.set_comparison_owner(None);
        Ok(typer)
    }

    /// The index of the source file of the unit that `span` is in, the file entered for code of
    /// `typeChecks` or a library.
    pub fn file_of(&self, span: Span) -> usize {
        if span.is_in_other_source() {
            return self.files.current;
        }
        self.files.file_at(span.in_own_source().without_inlined_call().start())
    }

    pub fn typed(&mut self, id: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        if self.depth >= MAX_DEPTH {
            return self.unsupported(id, "nesting too deep");
        }
        let outer_cycle = self.syms.cycle.take();
        let outer_naming = self.syms.naming.replace(id);
        self.depth += 1;
        let capture = self.unadapted_capture(id);
        self.type_uniques(id);
        let outer = self.u.set_opaque_view(OpaqueView::of_source(ctx.owner));
        let nulls = self.null_mode(ctx);
        let outer_nulls = self.u.set_null_mode(nulls);
        let site = Site { nesting: self.levels.nesting(ctx.level), span: self.ast.span(id) };
        let outer_site = self.constraint.set_site(site);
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
        if capture {
            self.capture_unadapted(id, tree);
        }
        let adapted = self.adapt(tree, pt, ctx);
        let adapted = self.structural_call(adapted, inner);
        self.locked_vars = locked;
        if let Err(what) = self.reinterpolate((tree, adapted), pt, vars) {
            self.unsupported(id, what);
        }
        self.u.set_opaque_view(outer);
        self.u.set_null_mode(outer_nulls);
        self.constraint.set_site(outer_site);
        self.depth -= 1;
        self.syms.naming = outer_naming;
        match std::mem::replace(&mut self.syms.cycle, outer_cycle) {
            Some(cyclic) => self.cyclic_reference_tree(id, cyclic, ctx),
            None => adapted,
        }
    }
}
