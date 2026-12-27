// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Trees whose type conforms neither to the expected type nor converts to it (dotty's
//! `TypeMismatch`), with the note of a conversion not searched or a match type that does not reduce.

use super::Typer;
use super::constants::{is_numeric, of_type};
use super::patterns::MAX_ALIAS_STEPS;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId, VarId};

/// Parts of a type's text that dotty's message shows otherwise: no Scala type, an anonymous
/// class (`Object with B {...}`), a wildcard's Java `Object` bound (`? >: B`).
pub const UNSHOWN: [&str; 6] = ["<notype", "<error", "<none", "<TEMPLATE", "$anon", "<: Object"];

/// The expected type as dotty's `TypeMismatch` shows it, with its `where:` clause.
struct ReportedPt {
    pt: TypeId,
    /// The `where:` clause on the open variables `pt` names by their type parameters, empty
    /// without them.
    clause: String,
    /// The type parameters that name those variables.
    explained: Vec<SymbolId>,
    /// Those variables.
    vars: Vec<VarId>,
}

impl Typer<'_> {
    /// Reports dotty's `TypeMismatch` for `tree`, whose type neither conforms to `pt`
    /// nor converts to it, with the note of a conversion not searched (`TooUnspecific`) and of a
    /// match type that does not reduce, and the `where:` clause on the open type variables of a
    /// call's type parameters `pt` names, as `C` of `Setter[Int, C]` for the argument of
    /// `def andThen[C](o: Setter[B, C])`; an error tree, also, without a report, where an error
    /// reported before is part of one of the types. `None`, a refusal, after a refusal that is
    /// no error's or bounds propagated too deeply, where the tree is synthetic, dotty may still
    /// conform or convert it (`mismatch_uncertain`), `pt` is a context function type, the found
    /// type holds open type variables, or, outside the code of `typeChecks`, dotty's message
    /// shows the types otherwise (`mismatch_text`).
    pub fn type_mismatch(&mut self, tree: TNodeId, pt: TypeId) -> Option<TNodeId> {
        let span = self.written_span(tree);
        let found = self.tpd.tpe(tree);
        let found = self.zonk(found);
        let parts = [self.type_parts(found), self.type_parts(pt)].concat();
        if self.diags.has_errors() && parts.into_iter().any(|p| matches!(self.u.ty(p), Type::Error)) {
            return Some(self.error_tree(span));
        }
        let refused =
            self.unsupported.as_ref().is_some_and(|r| !r.is_error()) || self.constraint.is_exhausted();
        if refused || span.is_synthetic() || !span.exists() || self.mismatch_uncertain(tree, pt) {
            return None;
        }
        let reported = self.reported_pt(found, pt).filter(|r| !self.is_context_function_type(r.pt))?;
        let (pt, clause) = (reported.pt, reported.clause);

        let widened = self.u.widen(found);
        let note = self.match_reduction_note(found, pt)?;
        let stuck_pt = self.u.stuck_case(pt).is_some();
        let unspecific = self.too_unspecific(widened, pt);
        let named = !reported.explained.is_empty();
        let text = match self.mismatch_text(found, widened, pt, stuck_pt || named, &reported.explained) {
            _ if unspecific && !note.is_empty() => return None,
            _ if named && (unspecific || !note.is_empty()) => return None,
            None if named => return None,
            None if self.checked_code.is_none() => return None,
            text => text,
        };
        let (found_text, required) = text.unwrap_or_else(|| (self.u.show_user(found), self.u.show_user(pt)));
        let mut msg = super::errors::type_mismatch(&found_text, &required);
        if unspecific {
            msg.text += &super::errors::too_unspecific_note(&required);
        }
        msg.text += &note;
        if named {
            msg.text += &format!("\n\n{clause}");
            self.note_explained_bounds(&reported.vars);
        }
        self.diags.error_at(span.start(), span.end(), span.point(), msg);
        Some(self.error_tree(span))
    }

    /// Tells whether dotty may still type `tree`, which neither conforms to `pt` nor converts to
    /// it, with `pt`: it conforms to `pt` with the open type variables of `pt` approximated by
    /// wildcards, none of them a type constructor, the typer decides the conformance with less than
    /// dotty (`mismatch_beyond_typer`, `mismatch_doubtful`), or a numeric constant converts.
    pub fn mismatch_uncertain(&mut self, tree: TNodeId, pt: TypeId) -> bool {
        let found = self.tpd.tpe(tree);
        if self.mismatch_beyond_typer(pt) {
            return true;
        }
        let parts = self.type_parts(pt);
        let applies_var = |p: &TypeId| self.u.applied(*p).is_some_and(|(c, _)| self.u.var(c).is_some());
        let open = parts.iter().any(|&p| matches!(self.u.ty(p), Type::Var(_)));
        if open && !parts.iter().any(applies_var) {
            let approximated = self.types().wild_approx(pt);
            if self.types().frozen_conforms(found, approximated) {
                return true;
            }
        }
        if self.mismatch_doubtful(found, pt) {
            return true;
        }
        self.u.stuck_case(pt).is_none() && self.constant_converts(tree, found, pt)
    }

    /// Determines the found and required types as dotty's message shows them, or as `show_user`
    /// shows them where dotty's printer may show them otherwise; a type parameter of a method in
    /// `pt` by its name if `method_params`. `None` where dotty's message would tell two types of
    /// one name apart or explain a bounded type parameter other than those of `explained` in a
    /// `where` clause, shows a singleton otherwise, or a type shows as no Scala type.
    pub fn mismatch_text(
        &mut self,
        found: TypeId,
        widened: TypeId,
        pt: TypeId,
        method_params: bool,
        explained: &[SymbolId],
    ) -> Option<(String, String)> {
        if !self.distinct_names(&[found, widened, pt])
            || self.mentions_bounded_param_but(&[found, widened, pt], explained)
            || !self.singletons_shown_as_dotty(&[found, widened, pt])
            || widened != found && !self.singleton_shown_as_dotty(widened)
        {
            return None;
        }
        let found_text = self.found_text(found).unwrap_or_else(|| self.shown_found(found, widened));
        let required = match self.plain_text_with(pt, method_params).or_else(|| self.found_text(pt)) {
            Some(text) => text,
            None => {
                let widened_pt = self.u.widen(pt);
                self.shown_found(pt, widened_pt)
            }
        };
        let unshown = |s: &str| UNSHOWN.iter().any(|u| s.contains(u));
        (!unshown(&found_text) && !unshown(&required)).then_some((found_text, required))
    }

    /// The span of `tree`, as written for the constructor call `new C` stands for and, pointing
    /// at its start, for the block of a closure.
    fn written_span(&self, tree: TNodeId) -> Span {
        let span = self.tpd.span(tree);
        if let T::Block { expr, .. } = *self.tpd.tree(tree)
            && matches!(self.tpd.tree(expr), T::Closure { .. })
        {
            let closure = self.tpd.span(expr);
            return Span::new(closure.start(), closure.end(), closure.start());
        }
        let T::Apply { fun, args } = *self.tpd.tree(tree) else { return span };
        match *self.tpd.tree(fun) {
            T::Select { qualifier, .. }
                if span.is_synthetic()
                    && self.tpd.items(args).is_empty()
                    && matches!(self.tpd.tree(qualifier), T::New { .. }) =>
            {
                Span::new(span.start(), span.end(), span.start())
            }
            _ => span,
        }
    }

    /// `pt` as dotty's `TypeMismatch.reported` shows it for `found`, its open variables named by
    /// the type parameters they stand for and explained in its `where:` clause, empty without
    /// them; `None` where that is not certain.
    fn reported_pt(&mut self, found: TypeId, pt: TypeId) -> Option<ReportedPt> {
        let upper = self.vars_by_reported_bounds(pt);
        let plain =
            |pt| Some(ReportedPt { pt, clause: String::new(), explained: Vec::new(), vars: Vec::new() });
        match (self.has_vars(found), self.has_vars(pt)) {
            (true, _) => None,
            (false, false) => plain(pt),
            _ if self.types().frozen_conforms(found, upper) => None,
            _ if !self.has_vars(upper) => plain(upper),
            _ => {
                let (shown, named) = self.vars_by_origins(upper)?;
                let clause = self.where_clause(&named).filter(|_| !self.has_vars(shown))?;
                let (vars, explained) = named.into_iter().unzip();
                Some(ReportedPt { pt: shown, clause, explained, vars })
            }
        }
    }

    fn has_vars(&mut self, t: TypeId) -> bool {
        let parts = self.type_parts(t);
        parts.into_iter().any(|p| matches!(self.u.ty(p), Type::Var(_) | Type::Wildcard(_) | Type::Error))
    }

    /// Whether `found` is a numeric constant dotty converts to the primitive class of `pt` (dotty's
    /// `Constant.convertTo`), which it does not to a singleton, an intersection or a type
    /// `bounded_by_nothing`; or `tree`, of a type other than a constant and not an ascription,
    /// denotes a constant.
    fn constant_converts(&mut self, tree: TNodeId, found: TypeId, pt: TypeId) -> bool {
        let c = match *self.u.ty(found) {
            Type::Constant(tag, bits) => of_type(tag, bits),
            Type::Str(_) => None,
            _ if matches!(self.tpd.tree(tree), T::Typed { .. }) => None,
            _ => self.constant_of(tree),
        };
        let Some(c) = c.filter(is_numeric) else { return false };
        if self.u.is_singleton(pt) {
            return false;
        }
        if self.class_bound(pt).is_none() {
            let dealiased = self.u.dealias(pt);
            return !matches!(self.u.ty(dealiased), Type::And(..)) && !self.bounded_by_nothing(pt);
        }
        self.convert_constant(&c, pt).is_some()
    }

    /// Whether `pt` is `Nothing` or an abstract type whose lower bounds lead to `Nothing` (dotty's
    /// `classBound` in `Constant.convertTo`).
    fn bounded_by_nothing(&mut self, pt: TypeId) -> bool {
        let mut t = pt;
        for _ in 0..MAX_ALIAS_STEPS {
            let dealiased = self.u.dealias(t);
            let s = match *self.u.ty(dealiased) {
                Type::Sym(_, s) => s,
                Type::TypeRef(p, n) => {
                    let Some(s) = self.u.resolve(p, n, true) else { return false };
                    s
                }
                _ => return false,
            };
            if !matches!(self.u.symbol(s).kind, Kind::TypeParam | Kind::Type) {
                return s == self.u.defn().nothing;
            }
            let info = self.u.info(s);
            let Type::Bounds(lo, _) = *self.u.ty(info) else { return false };
            t = lo;
        }
        false
    }
}
