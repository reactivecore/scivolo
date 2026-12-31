// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//   compiler/src/dotty/tools/dotc/transform/Inlining.scala
//! dotty's `inlining` phase: each call of an inline method that is not itself in an inline method,
//! replaced by an `Inlined` tree of the method's body with the arguments bound (`Inlining`,
//! `Inlines.inlineCall`).

mod access;
mod around_search;
mod array_spreads;
mod avoid;
mod avoid_members;
mod beta;
mod blocks;
mod call_skolems;
mod changed_owners;
mod class_parts;
mod class_tparams;
mod code_errors;
mod code_of;
mod code_of_refs;
mod compiletime;
mod compiletime_errors;
mod const_fold;
mod constants;
mod copied_quote_tags;
mod copy;
mod copy_classes;
mod enclosing_calls;
mod erased;
mod error_sources;
mod escaped_variables;
mod expand;
mod expanded_classes;
mod expansion_errors;
mod healed_quotes;
mod host;
mod implicit_args;
mod implicit_expansions;
mod implicit_scopes;
mod inline_call;
mod inner_opaque_this;
mod local_implicits;
mod macro_annotations;
mod macro_answers;
mod macro_definitions;
mod macro_impls;
mod macro_runs;
mod macro_trees;
mod macros;
mod no_inits;
mod opaque_paths;
mod opaque_proxies;
mod opaque_results;
pub mod outer_this;
mod phase;
mod prefix_seen;
mod proxies;
mod purity;
mod questions;
mod quote_match;
mod quote_matcher;
mod quote_owners;
mod quoted;
mod reduce;
mod reflect;
mod reflect_applies;
mod reflect_args;
mod reflect_beta;
mod reflect_class_symbol;
mod reflect_classes;
mod reflect_constructors;
mod reflect_defs;
mod reflect_lambdas;
mod reflect_methods;
mod reflect_positions;
mod reflect_term_symbol;
mod reflect_trees;
mod reflect_type_shapes;
mod reflect_vals;
mod repeated_definitions;
mod repeated_errors;
mod reselect;
mod result_args;
mod retype;
mod retyped;
mod retyped_if;
mod skolems;
mod specialize_eq;
mod splice;
mod spliced_types;
mod static_opaque_this;
mod static_opaques;
mod this_proxy;
mod transparent;
mod tuple_intrinsics;
mod type_checks;
mod type_eval;
mod typed_copier;
mod unapply_fun;
mod underlying;
mod unsupported;
mod unused;

pub use around_search::AroundSearch;
pub use changed_owners::{Copies, FilledHole, Filling, Fillings};
pub use code_errors::{CHECKED_SOURCE, CheckedCall, CodeError, ErrorKind, code_errors};
pub use enclosing_calls::EscapedExpansion;
pub use erased::is_erased_value;
pub use host::{CheckedErrors, Host, ImportSelector, Lent};
pub use implicit_scopes::implicit_scopes_at;
pub use local_implicits::{import_selectors, is_implicit_def};
pub use macros::{
    AnnotationCall, Annotations, Expanded, MacroArg, MacroCall, MacroError, MacroRefusal, Macros, Quoted,
    Reports, SUSPENDED,
};
pub use purity::Purity;
pub use questions::{Answer, Asked, CallArg, OverloadedCall, ParkedRun, Question, Search};
pub use quote_match::bound_types;
pub use quote_matcher::quote_match;
pub use reflect::Reflect;
pub use reflect_type_shapes::Lambdas;
pub use spliced_types::SplicedQuote;
pub use unsupported::Unsupported;

use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tpd};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use syntax::names::{FreshNames, Names};
use tasty::{SymbolId, Universe};

pub struct Inlining<'a> {
    pub u: &'a mut Universe,
    pub tpd: &'a mut Tpd,
    pub names: &'a mut Names,
    pub fresh: &'a mut FreshNames,
    /// The definition of each inline method of the unit with a body.
    bodies: FxHashMap<SymbolId, TNodeId>,
    /// How many inline calls are being expanded, one inside another.
    depth: u32,
    /// The staging level of the tree being transformed: inside a quote's body, calls stay.
    staging: i32,
    /// The class enclosing the call being expanded.
    pub enclosing_class: Option<SymbolId>,
    /// The owner of the children of the tree being retyped.
    pub owner: Option<SymbolId>,
    /// The spans of the calls being expanded, one inside another, outermost first.
    calls: Vec<Span>,
    /// The classes of the unit whose templates run code.
    with_inits: FxHashSet<SymbolId>,
    /// Whether only calls of transparent inline methods expand, as in the typer.
    transparent_only: bool,
    /// Whether every inline call expands: in the condition of an inline `if` or the selector of
    /// an inline match (dotty's `Mode.ForceInline`).
    force_inline: bool,
    host: &'a mut dyn Host,
    /// The context of the outermost call being expanded.
    pub ctx: Option<Ctx>,
    /// The span of the outermost call being expanded.
    pub outermost_span: Span,
    /// Where the innermost expansion counts its errors.
    errors: expansion_errors::ErrorScope,
    /// The span of the first call whose expansion reported an error.
    failed_at: Option<Span>,
    /// Whether the code being expanded is the code of `typeChecks`.
    pub checked: bool,
    /// The span of the outermost inline call around the code of `typeChecks` being expanded, if
    /// it is in an expansion (dotty's `enclosingInlineds.last`).
    pub enclosing_call: Option<Span>,
    /// Whether the code being expanded expands after dotty's typer, in its inlining phase: in the
    /// expansion of a call of a non-transparent method, not while typing.
    after_typer: bool,
    /// Whether the code being expanded is in the expansion of a transparent call.
    in_transparent: bool,
    /// The errors reported while an implicit argument found after the typer is expanded to
    /// check it, `None` outside such an expansion.
    speculative_errors: Option<usize>,
    /// The `Inlined` trees from the typer whose expansion holds the code being expanded, outermost
    /// first (dotty's `enclosingInlineds`): each tree's span, and the context of its call if the
    /// typer recorded one, with the tree.
    typer_calls: Vec<(Span, Option<(Ctx, TNodeId)>)>,
    /// The context of the outermost tree of `typer_calls` that the code being expanded, inlined from
    /// outside its call, has left, with the tree.
    left_call: Option<(Ctx, TNodeId)>,
    /// The inline calls and quotes around the code being expanded, outermost first, without those
    /// that code inlined from outside a call has left (dotty's `enclosingInlineds`).
    enclosing: Vec<enclosing_calls::EnclosingCall>,
    /// Whether the code being expanded is in code inlined from outside a call.
    outside_call: bool,
    /// The implicits that tree defines, while a call inside it without a context of its own
    /// expands in its context and is not found in it.
    pub outer_implicits: Vec<SymbolId>,
    /// The scopes of the implicits that tree defines in which such a call is, outermost first.
    pub outer_scopes: Vec<local_implicits::Scope>,
    /// Whether the code being expanded is in the scope of an implicit it defines other than by a
    /// block statement or a `summonFrom` case.
    pub local_implicits: bool,
    /// The scopes of the implicits block statements of the code being expanded define and of its
    /// import statements, in which it is, outermost first.
    pub scopes: Vec<local_implicits::Scope>,
    /// Whether the code being retyped is a macro's result, whose references to methods with a
    /// using clause take their implicit arguments.
    pub in_macro_result: bool,
    /// The refusals of the definitions in package clauses whose inline calls did not expand.
    pub refusals: Vec<Unsupported>,
    /// The reason of each macro expansion refused, by the span of its splice.
    pub macro_refusals: Vec<(Span, MacroRefusal)>,
    /// The library inline methods whose bodies are being expanded, outermost first, with their
    /// definitions.
    expanding: Vec<(SymbolId, TNodeId)>,
    /// The line and column of each error reported in inlined library code of the last
    /// `typeChecks` code, by the error's span; `None` where they are not known for sure.
    error_sources: Vec<(Span, Option<(String, usize)>)>,
}

impl AsMut<Tpd> for Inlining<'_> {
    fn as_mut(&mut self) -> &mut Tpd {
        self.tpd
    }
}

impl<'a> Inlining<'a> {
    /// The span of the call being expanded.
    pub fn call_span(&self) -> Span {
        self.calls.last().copied().unwrap_or(Span::NONE)
    }

    /// Makes `under`, separator `sep` and the next number for both in the file of the outermost
    /// call, the file entered for one in library code.
    pub fn fresh_name(&mut self, under: &str, sep: &'static str) -> syntax::names::Name {
        let own = self.host.file_of(self.outermost_span);
        let file = self.fresh.counting_file(self.outermost_span, own, under);
        self.fresh.next_unique(file, self.names, under, sep)
    }

    /// Makes a name as `fresh_name` for the binding of an inline parameter `under`, which is always
    /// dropped (dotty's `dropUnusedDefs`).
    fn dropped_name(&mut self, under: &str, sep: &'static str) -> syntax::names::Name {
        let own = self.host.file_of(self.outermost_span);
        let file = self.fresh.counting_file_unread(self.outermost_span, own, under);
        self.fresh.next_unique(file, self.names, under, sep)
    }

    pub fn new(
        (u, tpd): (&'a mut Universe, &'a mut Tpd),
        (names, fresh): (&'a mut Names, &'a mut FreshNames),
        host: &'a mut dyn Host,
        transparent_only: bool,
    ) -> Self {
        let errors = expansion_errors::ErrorScope::outside(host.error_count().0);
        Inlining {
            u,
            tpd,
            names,
            fresh,
            bodies: FxHashMap::default(),
            depth: 0,
            staging: 0,
            enclosing_class: None,
            owner: None,
            calls: Vec::new(),
            with_inits: FxHashSet::default(),
            transparent_only,
            force_inline: false,
            host,
            ctx: None,
            outermost_span: Span::NONE,
            errors,
            failed_at: None,
            checked: false,
            enclosing_call: None,
            after_typer: false,
            in_transparent: false,
            speculative_errors: None,
            typer_calls: Vec::new(),
            left_call: None,
            enclosing: Vec::new(),
            outside_call: false,
            outer_implicits: Vec::new(),
            outer_scopes: Vec::new(),
            local_implicits: false,
            scopes: Vec::new(),
            in_macro_result: false,
            refusals: Vec::new(),
            macro_refusals: Vec::new(),
            expanding: Vec::new(),
            error_sources: Vec::new(),
        }
    }
}
