// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! The code of `scala.compiletime.testing.typeChecks` parsed and typed in the context of the
//! call (dotty's `Inlines.Intrinsics.compileForErrors`).

use super::did_you_mean::{JDK_ROOTS, close};
use super::implicits::OUTSIDE_BOUNDS;
use super::{Pt, Recorded, Typer};
use crate::ctx::{Ctx, Mode};
use crate::inlining::{CHECKED_SOURCE, CheckedErrors, ErrorKind, code_errors};
use crate::tpd::{MatchKind, TNodeId, Tpd, Tree as T};
use names::nme;
use rustc_hash::FxHashMap;
use syntax::ast::{NodeId, TName, Tree};
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::diag::Level;
use syntax::names::Names;
use syntax::parse::Parser;
use syntax::source::SourceFile;
use tasty::tags::SYNTHETIC;
use tasty::{Flags, Kind, Symbol, SymbolId, VarId};

/// The refusal of code of `typeChecks` with errors after a refusal an attempt in it undid.
const UNDONE_REFUSAL: &str = "errors of typeChecks code after an undone refusal";

impl Typer<'_> {
    /// Statements `code` as a block typed in `ctx`, owned by a synthetic value of the context's
    /// owner, its spans in another source at the offsets of `code`; the errors if parsing or
    /// typing them reports one, whose diagnostics and the constructs outside the subset it holds
    /// are dropped (dotty's `compileForErrors` up to the typer). A call whose inferred type
    /// arguments cannot be within their bounds, as `new Sink[Int, String](1).zip(that)` for
    /// `def zip[A <: Int, B >: String <: A]`, is an error that is not listed (`PostTyper`'s E057).
    pub fn typed_code_in(&mut self, code: &str, ctx: Ctx) -> Result<TNodeId, CheckedErrors> {
        let source = SourceFile::new(CHECKED_SOURCE, code);
        let mut p = Parser::new(&source, self.names, Config::default());
        p.ast = std::mem::take(&mut *self.ast);
        p.fresh = std::mem::take(&mut *self.fresh);
        let first = p.ast.node(Tree::Empty).index();
        let block = p.parse_block();
        let syntax_errors = code_errors(&p.s.diags.items, ErrorKind::Parser, None);
        let parsed = !p.s.diags.has_errors();
        let cfg = p.s.cfg;
        let block = parsed.then(|| {
            Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, &source, cfg).expr(block)
        });
        let desugared = !p.s.diags.has_errors();
        let end = p.ast.node(Tree::Empty).index();
        *self.ast = std::mem::take(&mut p.ast);
        *self.fresh = std::mem::take(&mut p.fresh);
        for i in first..end {
            let node = self.ast.get_mut(NodeId::new(i));
            node.span = node.span.in_other_source();
        }
        if !parsed {
            return Err(syntax_errors);
        }
        let block = block.filter(|_| desugared).ok_or(None)?;
        let dummy = self.u.define(Symbol {
            name: "$typingDummy".to_owned(),
            kind: Kind::Val,
            owner: None,
            flags: Flags(1 << SYNTHETIC),
            target: None,
            is_extern: false,
            name_kind: tasty::NameKind::Simple,
            decls: Vec::new(),
            tree: None,
        });
        self.u.set_owner(dummy, ctx.owner);
        self.u.set_info(dummy, tasty::ANY);
        let (mark, erasure_mark) = (self.diags.items.len(), self.late.erasure.items.len());
        let (expansion_mark, deferred_mark) = (self.late.expansions.len(), self.deferred_marks());
        let completion_mark = self.late.completion_refusals.len();
        let around = self.history.enter_checked_code();
        let rejected_mark = self.history.failed_inlines.rejected_len();
        let watched = self.constraint.watched_changes();
        let outer = (self.unsupported.take(), self.checked_code.replace((block, None)));
        let outer_summons = std::mem::take(&mut self.checked_summons);
        let ctx = ctx.with_owner(dummy).with_mode(ctx.mode.without(Mode::CANDIDATE));
        let typed = self.typed(block, Pt::Any, ctx);
        self.report_deferred_errors_since(typed, deferred_mark, mark);
        self.history.failed_inlines.truncate_rejected(rejected_mark);
        self.history.leave_checked_code(around);
        if self.constraint.watched_changes() != watched {
            self.unlisted_messages();
        }
        let first_refusal = std::mem::replace(&mut self.checked_code, outer.1).and_then(|(_, n)| n);
        let refused = std::mem::replace(&mut self.unsupported, outer.0);
        let completed = self.checked_completion_refusal(completion_mark);
        let outside_bounds = |r: &Recorded| completed.is_none() && r.is(OUTSIDE_BOUNDS);
        let rejected = refused.as_ref().is_some_and(outside_bounds);
        let refused = refused.or(completed).filter(|_| !rejected);
        let summons = std::mem::replace(&mut self.checked_summons, outer_summons);
        let end = first_refusal.unwrap_or(self.diags.items.len()).max(mark);
        let errors = self.diags.items[mark..end].iter().filter(|d| d.level == Level::Error).count();
        let listed = match first_refusal {
            None if !summons => {
                code_errors(&self.diags.items[mark..], ErrorKind::Typer, self.checked_call.within)
            }
            _ => None,
        };
        self.late.expansions.truncate(expansion_mark);
        let undone = refused.is_none() && self.diags.items[end..].iter().any(|d| d.level == Level::Error);
        if errors == 0 && !rejected && self.unsupported.is_none() {
            let span = self.ast.span(block);
            self.unsupported =
                refused.or_else(|| undone.then(|| Recorded::new(span, UNDONE_REFUSAL.to_owned())));
        }
        if let (Some((_, first)), Some(f)) = (&mut self.checked_code, first_refusal) {
            *first = Some(first.unwrap_or(mark).min(f).min(mark));
        }
        self.retract_checked_code_diags(mark);
        self.late.erasure.items.truncate(erasure_mark);
        if errors > 0 || rejected {
            return Err(listed);
        }

        if let Err(what) = self.zonk_subtree(typed) {
            let span = self.ast.span(block);
            self.unsupported_at(span, what);
        }
        Ok(typed)
    }

    /// `MissingIdent` for identifier `id` named `name` of the code of `typeChecks`, outside a
    /// pattern, if no binding of all levels of `ctx` and no root package of the JDK has its name;
    /// `None` otherwise. With a binding or JDK root package of a name close to it, which dotty's
    /// hint may suggest, the messages of the code are not listed.
    pub fn unbound_in_checked_code(&mut self, id: NodeId, name: TName, ctx: Ctx) -> Option<TNodeId> {
        if ctx.mode.is(Mode::PATTERN) || !self.in_checked_code(id) {
            return None;
        }
        let text = self.text(name.name).to_owned();
        let b = self.bindings(ctx)?;
        let names: Vec<&str> = b
            .found
            .iter()
            .map(|(n, ..)| n)
            .chain(&b.left_out)
            .chain(&b.unknown)
            .map(String::as_str)
            .chain(JDK_ROOTS)
            .collect();
        if names.iter().any(|&n| n == text || n.trim_end_matches('$') == text) {
            return None;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let hinted = names.iter().any(|&n| close(&units, n) || close(&units, n.trim_end_matches('$')));
        let error = self.error(id, super::errors::not_found(&text, name.is_type, ""));
        if hinted {
            self.unlisted_messages();
        }
        Some(error)
    }

    /// Whether tree `id` is in the code of `typeChecks` being typed.
    pub fn in_checked_code(&self, id: NodeId) -> bool {
        self.checked_code.is_some_and(|(root, _)| self.ast.exists_subtree(root, &|_, n| n == id))
    }

    /// Marks the errors of the code of `typeChecks` being typed as not listed if one of `bodies`,
    /// the transparent inline bodies of an expansion in it, has a `summonFrom` without a `case _`.
    pub fn note_checked_summons(&mut self, bodies: &FxHashMap<SymbolId, TNodeId>) {
        if self.checked_code.is_none() || self.checked_summons {
            return;
        }
        let (tpd, names) = (&self.tpd, &*self.names);
        let without_fallback = |t: TNodeId| match *tpd.tree(t) {
            T::Match { selector: None, cases, kind: MatchKind::Inline } => {
                !tpd.items(cases).iter().any(|&c| is_fallback(tpd, names, c))
            }
            _ => false,
        };
        self.checked_summons = bodies.values().any(|&b| tpd.exists(b, without_fallback));
    }

    /// Watches the bounds of type variables `vars` a `where:` clause of the code of `typeChecks`
    /// explains, which dotty's message shows as they are after typing.
    pub fn note_explained_bounds(&mut self, vars: &[VarId]) {
        if self.checked_code.is_some() {
            vars.iter().for_each(|&v| self.constraint.watch(v));
        }
    }

    /// Marks the messages of the code of `typeChecks` reported so far as not certain, as a
    /// refusal does, so that `typeCheckErrors` does not list them.
    pub fn unlisted_messages(&mut self) {
        let reported = self.diags.items.len();
        if let Some((_, first)) = &mut self.checked_code {
            *first = Some(first.map_or(reported, |f| f.min(reported)));
        }
    }
}

/// Whether case `c` of an inline match is `case _` without a guard.
fn is_fallback(tpd: &Tpd, names: &Names, c: TNodeId) -> bool {
    let T::CaseDef { pat, guard: None, .. } = *tpd.tree(c) else { return false };
    matches!(*tpd.tree(pat), T::Ident { name } if names.text(name.name) == nme::WILDCARD)
}
