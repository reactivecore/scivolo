// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Implicit arguments dotty reports missing or ambiguous (its `MissingImplicitArgument`), where
//! the search certainly fails as dotty's does and its message is known.

use super::super::super::checked_unsupplied::Listing;
use super::super::super::mismatch_args::Arg;
use super::super::super::{Typer, errors};
use super::super::unsettled::is_underspecified;
use super::ImplicitClause;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::flags as f;
use syntax::ast::{Ast, NodeId, Span, Tree};
use syntax::diag::Message;
use tasty::{Kind, SymbolId, TypeId};

const IMPLICIT_AMBIGUOUS: &str = "scala.annotation.implicitAmbiguous";

impl ImplicitClause {
    /// Reports that no implicit argument was found for parameter `param` of type `formal` of an
    /// outermost search and returns an error tree, where dotty reports it with the same text, or
    /// in the code of `typeChecks` with a text `typeCheckErrors` does not list; `None` leaves the
    /// failure to the caller.
    pub fn unsupplied(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        let formal = t.types().zonk(formal);
        if let Some(error) = self.missing_given(t, param, formal) {
            return Some(error);
        }
        if !t.history.open.is_empty() {
            return None;
        }
        if let Some(error) = self.too_unspecific(t, param, formal) {
            return Some(error);
        }
        if let Some(error) = self.unsynthesized(t, param, formal) {
            return Some(error);
        }
        if let Some(error) = self.negation_found(t, param, formal) {
            return Some(error);
        }
        if let Some(error) = self.candidate_unsupplied(t, param, formal) {
            return Some(error);
        }
        if let Some(error) = self.candidate_mismatched(t, param, formal) {
            return Some(error);
        }
        if let Some(error) = self.largest_failure(t, param, formal) {
            return Some(error);
        }
        if let Some(error) = self.open_unsupplied(t, param, formal) {
            return Some(error);
        }
        if t.unsuppliable(formal, (self.meth, self.tree), self.ctx)
            && let Some(text) =
                self.place(t, param).and_then(|place| self.not_found_text(t, param, formal, &place))
            && let Some(error) = self.reported(t, errors::missing_implicit(text))
        {
            return Some(error);
        }
        let listing = t.unsupplied_in_checked_code(formal, (self.meth, self.tree), self.ctx)?;
        let text = self.place(t, param).and_then(|place| self.not_found_text(t, param, formal, &place));
        let (listed, addendum) = match listing {
            Listing::Listed(addendum) => (true, addendum),
            Listing::Unlisted => (false, String::new()),
        };
        let msg = match &text {
            Some(text) => errors::missing_implicit(format!("{text}{addendum}")),
            None => errors::missing_given(
                &t.plain_text(formal).unwrap_or_default(),
                &format!("parameter {param}"),
            ),
        };
        t.error_at(self.at, msg);
        if !listed || text.is_none() {
            t.unlisted_messages();
        }
        Some(t.error_tree(t.tpd.span(self.tree)))
    }

    /// Reports `MissingImplicitArgument` for parameter `param` of type `formal` of the method the
    /// tree refers to, as for `def f(using Config) = ...; f` where no `Config` is defined
    /// anywhere, and returns an error tree; `None` where dotty may find a candidate, add an
    /// addendum or word the message otherwise.
    fn missing_given(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        if !surely_unsupplied(t, formal, self.ctx, self.at) {
            return None;
        }
        let place = self.place(t, param)?;
        let text = self.not_found_text(t, param, formal, &place)?;
        self.reported(t, errors::missing_implicit(text))
    }

    /// Reports that no search was attempted for parameter `param` of type `formal`, `Any` or
    /// `AnyRef`, as for `implicitly[Any]` (dotty's `TooUnspecific`), and returns an error tree.
    fn too_unspecific(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        let formal = t.types().zonk(formal);
        if !t.is_fully_defined(formal) || !is_underspecified(&mut t.types(), formal) {
            return None;
        }
        let (place, shown) = (self.place(t, param)?, t.message_text(formal)?);
        let text = format!(
            "No implicit search was attempted for {place}\nsince the expected type {shown} is not specific enough"
        );
        self.reported(t, errors::missing_implicit(text))
    }

    /// Reports the ambiguity of the two candidates the outermost search for parameter `param` of
    /// type `formal` found, as `Nil.max` finds `Ordering.Short` and `Ordering.Int`, and returns
    /// an error tree; `None` where dotty may word the message otherwise.
    pub fn ambiguous(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        let (a, b) = t.history.ambiguity.take()?;
        let place = self.place(t, param)?;
        let (a, b) = (candidate_shown(t, a.sym)?, candidate_shown(t, b.sym)?);
        let shown = self.formal_shown(t, formal)?;
        self.reported(t, errors::ambiguous_givens(&a, &b, &shown, &place))
    }

    /// `formal` as dotty's message shows it, the type variables of the method's type parameters
    /// that are still open shown by those parameters' names: `Ordering[B]`.
    fn formal_shown(&self, t: &mut Typer<'_>, formal: TypeId) -> Option<String> {
        let formal = t.types().zonk(formal);
        if t.types().open_vars(formal).is_empty() {
            return t.plain_text(formal);
        }
        let named = self.named_vars(t, formal)?;
        t.plain_text(named.checked)?;
        Some(t.u.show_user(named.shown)).filter(|text| !text.contains(['<', '?']))
    }

    /// Reports `msg` and returns an error tree if dotty reports it in this context.
    pub fn reported(&self, t: &mut Typer<'_>, msg: Message) -> Option<TNodeId> {
        let span = t.tpd.span(self.tree);
        if !t.certain_context(span, self.ctx) {
            return None;
        }
        t.error_at(self.at, msg);
        Some(t.error_tree(span))
    }

    /// Reports `msg` that no implicit of type `formal` was found and returns an error tree if
    /// dotty reports it in this context: as `reported`, and for a fully defined `formal` also in
    /// an argument of a polymorphic method (`Arg::Search`).
    pub fn reported_search(&self, t: &mut Typer<'_>, formal: TypeId, msg: Message) -> Option<TNodeId> {
        let span = t.tpd.span(self.tree);
        if !t.is_fully_defined(formal) || !t.certain_mismatch_context(span, self.ctx, Arg::Search) {
            return self.reported(t, msg);
        }
        t.error_at(self.at, msg);
        Some(t.error_tree(span))
    }
}

/// Candidate `sym` as dotty's `showLocated` shows it: `object Short in object Ordering`; `None`
/// if it carries an `implicitAmbiguous` message or its owner is shown otherwise.
pub fn candidate_shown(t: &mut Typer<'_>, sym: SymbolId) -> Option<String> {
    if t.u.is_annotated(sym, IMPLICIT_AMBIGUOUS) {
        return None;
    }
    let s = t.u.symbol(sym);
    let (name, owner) = (s.name.clone(), s.owner?);
    let shown = match t.u.is_module(sym) {
        true => format!("object {name}"),
        false => t.syms.described(t.u, sym),
    };
    let location = t.location(owner).filter(|l| !l.is_empty())?;
    Some(format!("{shown}{location}"))
}

/// Whether no implicit can have type `formal` for a search at `at` in `ctx`: a fully defined
/// class type of the unit, in a unit that derives no implicit, annotates nothing with
/// `implicitNotFound` and defines no implicit but local ones before `at` that the search does not
/// see, as the given of `{ given M = m; import n.* }` for the path `n`.
fn surely_unsupplied(t: &mut Typer<'_>, formal: TypeId, ctx: Ctx, at: Span) -> bool {
    if t.u.by_name(formal).is_some() || !t.types().is_fully_defined(formal) {
        return false;
    }
    let Some(c) = t.types().direct_class(formal) else { return false };
    let unit_class = t.syms.flags.contains_key(&c) && !t.u.is_module_class(c);
    let Ok(visible) = t.contextual_implicits(ctx, &mut |_, _| true) else { return false };
    let visible: Vec<SymbolId> = visible.into_iter().flatten().map(|c| c.sym).collect();
    let unseen_local = |n: NodeId| {
        let Some(&s) = t.syms.by_tree.get(&n) else { return false };
        let owner =
            t.u.symbol(s).owner.is_some_and(|o| !t.u.is_class(o) && t.u.symbol(o).kind != Kind::Package);
        owner && !visible.contains(&s) && t.ast.span(n).end() <= at.start()
    };
    let special = |ast: &Ast, n: NodeId| match *ast.tree(n) {
        Tree::Template { derived: Some(_), .. } => true,
        Tree::Ident { name } | Tree::Select { name, .. } => t.text(name.name) == "implicitNotFound",
        _ => {
            ast.mods_of(n).is_some_and(|m| {
                let flags = ast.modifiers(m).flags;
                flags.is(f::GIVEN_OR_IMPLICIT) && !flags.is(f::PARAM)
            }) && !unseen_local(n)
        }
    };
    unit_class && !t.ast.exists_subtree(t.unit, &special)
}
