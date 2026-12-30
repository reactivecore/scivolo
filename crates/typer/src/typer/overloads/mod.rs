// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

mod alternatives;
mod applicability;
mod apply_members;
mod by_result;
mod by_types;
mod called_types;
mod clause_params;
mod compatible;
mod errors;
mod macro_calls;
mod mapped;
mod named;
mod normalized;
mod parameterless;
mod poly;
mod poly_instances;
mod pretyped;
mod reference_args;
mod refinements;
mod resolve;
mod selection;
mod shapes;
mod skipped_clause;
mod specific;
mod term_member;
mod told_apart;
mod tupled_args;
mod unmatched_select;

pub use applicability::{ArgMatch, applicable_slots};
pub use called_types::ArgTypes;
pub use clause_params::refers_to_params;
pub use compatible::view_exists;
pub use errors::method_text;
pub use mapped::{leading_implicit, undefaulted_alternative};
pub use named::formal_of_arg;
pub use normalized::normalized_compatible;
pub use pretyped::untyped_arg_type;
pub use shapes::{unblocked_all, unknown_param_function};
pub use term_member::has_member;
pub use tupled_args::formal_takes_tuple;

use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::refusal_errors::{
    AMBIGUOUS_OVERLOAD, NO_EXPECTED_OVERLOAD, NO_MATCHING_OVERLOAD as NO_MATCH,
};
use crate::typer::{Pt, Refusal, Typer};
use syntax::ast::{NodeId, Tree};
use syntax::names::Name;
use tasty::{SymbolId, Type, TypeId};

/// Why alternatives are compared undecided: an implicit conversion outside the subset.
const UNDECIDED: Refusal = Refusal::gap("overload resolution with implicit conversions");
/// Why an alternative's result is not compared with the expected type: outside the subset.
const UNDECIDED_RESULT: Refusal = Refusal::gap("overload resolution by an undecided result type");
/// Why a function argument with modifiers is not resolved against the alternatives.
const MODIFIED_FUNCTION: Refusal = Refusal::gap("function argument with modifiers of an overload");
/// The error of arguments no alternative applies to, as `f(true)` among `def f(x: Int)` and
/// `def f(x: String)`.
pub const NO_APPLICABLE: Refusal = Refusal::error("no applicable alternative").reported_as(NO_MATCH);
/// The error of arguments no alternative may take as many of.
pub const NO_SIZE: Refusal = Refusal::error("no alternative with that many arguments").reported_as(NO_MATCH);
/// The error of arguments several alternatives apply to equally well.
pub const AMBIGUOUS: Refusal = Refusal::dotty_error("ambiguous overload").reported_as(AMBIGUOUS_OVERLOAD);
/// Why no alternative or several are chosen for a reference that is not applied.
pub const OVERLOADED_REFERENCE: Refusal = Refusal::gap("overloaded reference");
/// The error of a reference that is not applied, none of whose alternatives has the expected type,
/// as `f` among `def f(x: Int)` and `def f(x: String)` where a `Boolean => Int` is expected.
pub const NO_EXPECTED: Refusal =
    Refusal::error("no alternative of the expected type").reported_as(NO_EXPECTED_OVERLOAD);
/// Chooses the alternative an overloaded name denotes by what the context expects of it (dotty's
/// `resolveOverloaded`). Applied to arguments, as `f(1)` with `def f(x: Int)` and
/// `def f(x: Any)`, it takes the most specific alternative they apply to, by implicit conversions
/// only if none applies without; applied to type arguments, as `f[Int]`, those taking as many;
/// not applied, as in `val g: Int => Int = f`, the one fitting the expected type. Its methods take
/// the typer: arguments are typed while alternatives are compared, and comparing completes their
/// symbols. Resolving copies of the alternatives, as by a later argument clause in `f(1)(2)`, is
/// a nested resolution.
#[derive(Clone, Copy)]
pub struct Resolution {
    /// The type the alternatives are members of; none for local definitions and copies.
    prefix: Option<TypeId>,
    /// What the context expects of the reference.
    pt: Pt,
    /// The context the reference is typed in.
    ctx: Ctx,
    /// The term member selected of the reference, if it is a qualifier, and what is expected of
    /// the member.
    member: Option<(Name, Pt)>,
    /// Whether more than one argument is tupled when every alternative takes one, and the tuple of
    /// an infix call untupled otherwise; not for the alternatives type arguments are applied to,
    /// as `f[T](a, b)`, nor for copies.
    tupling: bool,
}

/// An alternative and the type it is a member of, as `apply` of a value's type beside methods.
pub type Member = (SymbolId, Option<TypeId>);

impl Resolution {
    /// Pairs each of `alts` with the prefix of the resolution.
    pub fn members(self, alts: &[SymbolId]) -> Vec<Member> {
        alts.iter().map(|&a| (a, self.prefix)).collect()
    }
}

/// Why an overloaded name denotes no alternative: the construct outside the subset or the error
/// dotty reports.
pub struct Unchosen {
    /// The construct outside the subset, or `NO_APPLICABLE`, `NO_SIZE` or `AMBIGUOUS`.
    pub what: Refusal,
    /// The alternatives that apply equally well, if the application is ambiguous.
    pub ambiguous: Option<Vec<SymbolId>>,
}

impl From<Refusal> for Unchosen {
    fn from(what: Refusal) -> Self {
        Unchosen { what, ambiguous: None }
    }
}

impl Typer<'_> {
    /// Chooses the alternative of `syms`, members of `prefix`, that `pt` selects in `ctx`: the
    /// only one, the only method taking as many arguments as `pt` supplies, or the one overload
    /// resolution picks.
    pub fn choose(
        &mut self,
        syms: &[SymbolId],
        prefix: Option<TypeId>,
        pt: Pt,
        ctx: Ctx,
    ) -> Result<SymbolId, Unchosen> {
        let syms = self.without_clashing(syms.to_vec());
        Resolution { prefix, pt, ctx, member: None, tupling: true }.choose(self, &syms)
    }

    /// Chooses as `choose` does the alternative of `syms` that reference `id` denotes, by the
    /// member selected of it if it is a qualifier; notes a reference to several that is not applied.
    pub fn choose_reference(
        &mut self,
        id: NodeId,
        (syms, prefix): (&[SymbolId], Option<TypeId>),
        pt: Pt,
        ctx: Ctx,
    ) -> Result<SymbolId, Unchosen> {
        let syms = self.without_clashing(syms.to_vec());
        if syms.len() > 1 && !matches!(pt, Pt::Fun(_) | Pt::PolyFun(_)) {
            self.late_views.note_overloaded(id);
        }
        let member = self.selected_members.get(&id).map(|s| s.member);
        Resolution { prefix, pt, ctx, member, tupling: true }.choose(self, &syms)
    }

    /// Checks whether the shapes of the arguments of `proto` exclude all of `syms`, members of
    /// `prefix`, as `(a, b) => a` excludes `def map[P](f: Path[T] => P)` (dotty's
    /// `narrowByShapes`).
    pub fn shapes_exclude(
        &mut self,
        syms: &[SymbolId],
        prefix: TypeId,
        proto: usize,
        ctx: Ctx,
    ) -> Result<bool, Refusal> {
        let resolution =
            Resolution { prefix: Some(prefix), pt: Pt::Fun(proto), ctx, member: None, tupling: true };
        resolution.shapes_exclude(self, syms, proto)
    }

    /// Checks whether an argument of type `arg` fits a parameter of type `param` in `ctx`,
    /// through an implicit conversion if `views` (dotty's `isCompatible`, else its direct
    /// applicability); `None` if undecided.
    pub fn compatible(&mut self, arg: TypeId, param: TypeId, views: bool, ctx: Ctx) -> Option<bool> {
        compatible::compatible(self, arg, param, views, ctx)
    }

    /// Checks whether arguments of types `args` fit the first parameter clause of `alt` seen
    /// from `prefix` in `ctx` as `arg_match` asks, through implicit conversions if `views`, as
    /// `f(1, "a")` fits `def f(x: Long, y: String)`; `None` if undecided.
    pub fn applicable(
        &mut self,
        alt: SymbolId,
        prefix: Option<TypeId>,
        args: &[TypeId],
        views: bool,
        arg_match: ArgMatch,
        ctx: Ctx,
    ) -> Option<bool> {
        applicability::applicable(self, alt, prefix, args, views, arg_match, ctx)
    }

    /// Checks `applicable` without conversions or capture, keeping the constraint on type
    /// variables it adds.
    pub fn applicable_constraining(
        &mut self,
        alt: SymbolId,
        prefix: Option<TypeId>,
        args: &[TypeId],
        ctx: Ctx,
    ) -> Option<bool> {
        let slots: Vec<Option<TypeId>> = args.iter().copied().map(Some).collect();
        applicability::applicable_with_vars(self, alt, prefix, &slots, false, ArgMatch::Compatible, ctx)
    }

    /// Finds the parameter types of the first clause of `alt` seen from `prefix`, a repeated one
    /// as its element type, and whether the last is repeated; of a polymorphic `alt` only if
    /// `poly`, its type parameters replaced by fresh type variables within their bounds.
    pub fn param_types(
        &mut self,
        alt: SymbolId,
        prefix: Option<TypeId>,
        poly: bool,
    ) -> Option<(Vec<TypeId>, bool)> {
        applicability::param_types(self, alt, prefix, poly)
    }

    /// Instantiates polymorphic type `info` of `owner` with fresh types: its type parameters
    /// replaced by abstract types within their bounds if `rigid`, else by type variables within
    /// them, or by the type arguments an overloaded `f[Int]` is resolved with (dotty's
    /// `constrained`, `newTypeParams`); `info` itself if not polymorphic.
    pub fn poly_instance(&mut self, info: TypeId, owner: SymbolId, rigid: bool) -> TypeId {
        poly_instances::poly_instance(self, info, owner, rigid)
    }

    /// Strips the leading implicit clauses off type `info` of method `meth`, references to their
    /// parameters made wildcards bounded by their types, and counts the clauses stripped (dotty's
    /// `stripImplicit` with `resultTypeApprox`).
    pub fn strip_implicit_clauses(&mut self, info: TypeId, meth: SymbolId) -> (TypeId, usize) {
        mapped::strip_implicit_clauses(self.u, info, meth)
    }

    /// Types argument `a` of the chosen alternative against its parameter type `formal`:
    /// `pretyped` adapted if overload resolution typed it before, else typed now; a named argument
    /// stays named (dotty's `typedNamedArg`).
    pub fn arg_against(&mut self, a: NodeId, pretyped: Option<TNodeId>, formal: TypeId, ctx: Ctx) -> TNodeId {
        if let Tree::NamedArg { name, arg } = *self.ast.tree(a) {
            let typed = self.arg_against(arg, pretyped, formal, ctx);
            let tpe = self.tpd.get(typed).tpe;
            return self.tpd.node(T::NamedArg { name, arg: typed }, self.ast.span(a), tpe, None);
        }
        match pretyped {
            Some(typed) => {
                let arg = self.to_sam(typed, formal).unwrap_or(typed);
                self.adapt(arg, Pt::Type(formal), ctx)
            }
            None => self.typed(a, Pt::Type(formal), ctx),
        }
    }

    /// Reports `NoMatchingOverload` for identifier `id` of methods `alts`, members of `prefix`,
    /// applied to the arguments of `pt` in `ctx`, or `AmbiguousOverload` if `ambiguous` of them
    /// match; `None` where dotty may word or decide it otherwise.
    pub fn overload_error(
        &mut self,
        id: NodeId,
        (alts, prefix): (&[SymbolId], Option<TypeId>),
        (pt, ctx): (Pt, Ctx),
        ambiguous: Option<Vec<SymbolId>>,
    ) -> Option<TNodeId> {
        Resolution { prefix, pt, ctx, member: None, tupling: true }.overload_error(self, id, alts, ambiguous)
    }

    /// Reports that no alternative of `alts`, members of `prefix`, has the value type `pt`
    /// expects of reference `id` in the code of `typeChecks` in `ctx`; `None` where dotty may
    /// recover.
    pub fn unmatched_in_checked_code(
        &mut self,
        id: NodeId,
        (alts, prefix): (&[SymbolId], Option<TypeId>),
        (pt, ctx): (Pt, Ctx),
    ) -> Option<TNodeId> {
        Resolution { prefix, pt, ctx, member: None, tupling: true }.unmatched_in_checked_code(self, id, alts)
    }

    /// Gives the tree for reference `id` when no alternative is chosen for `what`: an error tree
    /// when an argument of `pt` has a reported error, else `what` unsupported.
    pub fn unchosen(&mut self, id: NodeId, what: Refusal, pt: Pt) -> TNodeId {
        if self.unusable_for_inference(pt) {
            return self.error_tree(self.ast.span(id));
        }
        self.unsupported(id, what)
    }

    /// Checks whether a typed argument of `pt` has the error type in it and that error is
    /// reported (dotty's `unusableForInference`), as in `f(undefined)`.
    pub fn unusable_for_inference(&mut self, pt: Pt) -> bool {
        let Pt::Fun(proto) = pt else { return false };
        let args = self.protos[proto].typed.clone().unwrap_or_default();
        let reported = self.diags.has_errors() || self.unsupported.is_some();
        reported
            && args.into_iter().flatten().any(|a| {
                let tpe = self.tpd.tpe(a);
                let tpe = self.zonk(tpe);
                let tpe = self.u.widen(tpe);
                self.type_parts(tpe).into_iter().any(|p| *self.u.ty(p) == Type::Error)
            })
    }
}
