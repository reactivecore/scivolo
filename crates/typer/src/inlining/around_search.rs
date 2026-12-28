//! The expansion around an implicit search after the typer, which the inline candidates of the search
//! continue (dotty's search context, nested in that of the `InlineTyper`).

use super::enclosing_calls::EnclosingCall;
use super::local_implicits::Scope;
use super::{Inlining, MacroRefusal};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use rustc_hash::{FxHashMap, FxHashSet};
use std::mem::swap;
use syntax::ast::Span;
use tasty::SymbolId;

/// The fields of the `Inlining` that started a search, by their names there, without the staging
/// level and the counts of errors, which start anew for a candidate.
pub struct AroundSearch {
    bodies: FxHashMap<SymbolId, TNodeId>,
    with_inits: FxHashSet<SymbolId>,
    depth: u32,
    calls: Vec<Span>,
    ctx: Option<Ctx>,
    outermost_span: Span,
    enclosing_class: Option<SymbolId>,
    owner: Option<SymbolId>,
    checked: bool,
    enclosing_call: Option<Span>,
    after_typer: bool,
    in_transparent: bool,
    typer_calls: Vec<(Span, Option<(Ctx, TNodeId)>)>,
    left_call: Option<(Ctx, TNodeId)>,
    enclosing: Vec<EnclosingCall>,
    outside_call: bool,
    outer_implicits: Vec<SymbolId>,
    outer_scopes: Vec<Scope>,
    local_implicits: bool,
    scopes: Vec<Scope>,
    macro_refusals: Vec<(Span, MacroRefusal)>,
    expanding: Vec<(SymbolId, TNodeId)>,
}

impl Inlining<'_> {
    /// Takes the expansion out of `self`, for a search in it.
    pub fn take_around(&mut self) -> Box<AroundSearch> {
        let mut around = Box::new(AroundSearch {
            bodies: FxHashMap::default(),
            with_inits: FxHashSet::default(),
            depth: 0,
            calls: Vec::new(),
            ctx: None,
            outermost_span: Span::NONE,
            enclosing_class: None,
            owner: None,
            checked: false,
            enclosing_call: None,
            after_typer: false,
            in_transparent: false,
            typer_calls: Vec::new(),
            left_call: None,
            enclosing: Vec::new(),
            outside_call: false,
            outer_implicits: Vec::new(),
            outer_scopes: Vec::new(),
            local_implicits: false,
            scopes: Vec::new(),
            macro_refusals: Vec::new(),
            expanding: Vec::new(),
        });
        self.swap_around(&mut around);
        around
    }

    /// Exchanges the expansion `self` is in with `around`.
    pub fn swap_around(&mut self, around: &mut AroundSearch) {
        swap(&mut self.bodies, &mut around.bodies);
        swap(&mut self.with_inits, &mut around.with_inits);
        swap(&mut self.depth, &mut around.depth);
        swap(&mut self.calls, &mut around.calls);
        swap(&mut self.ctx, &mut around.ctx);
        swap(&mut self.outermost_span, &mut around.outermost_span);
        swap(&mut self.enclosing_class, &mut around.enclosing_class);
        swap(&mut self.owner, &mut around.owner);
        swap(&mut self.checked, &mut around.checked);
        swap(&mut self.enclosing_call, &mut around.enclosing_call);
        swap(&mut self.after_typer, &mut around.after_typer);
        swap(&mut self.in_transparent, &mut around.in_transparent);
        swap(&mut self.typer_calls, &mut around.typer_calls);
        swap(&mut self.left_call, &mut around.left_call);
        swap(&mut self.enclosing, &mut around.enclosing);
        swap(&mut self.outside_call, &mut around.outside_call);
        swap(&mut self.outer_implicits, &mut around.outer_implicits);
        swap(&mut self.outer_scopes, &mut around.outer_scopes);
        swap(&mut self.local_implicits, &mut around.local_implicits);
        swap(&mut self.scopes, &mut around.scopes);
        swap(&mut self.macro_refusals, &mut around.macro_refusals);
        swap(&mut self.expanding, &mut around.expanding);
    }
}
