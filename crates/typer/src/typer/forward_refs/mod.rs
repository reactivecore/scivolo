// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ForwardDepChecks.scala
//! References in a block to a definition of the block that a value definition between them
//! precedes: an error (dotty's `ForwardDepChecks`, without the self constructor call check).

use super::Typer;
use crate::defn::MIRRORED_MONO_TYPE;
use crate::tpd::{AnonMirror, TNodeId, Tpd, Tree as T};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::tags::LAZY;
use tasty::{SymbolId, Universe};

/// The definitions of one block by index, its statements, and its greatest index referred to so
/// far.
struct Level {
    index: FxHashMap<SymbolId, usize>,
    stats: Vec<TNodeId>,
    max: Option<(usize, Span, SymbolId)>,
}

/// A reference at `at` to `referred`, defined by tree `referred_def`, that extends over value
/// definition `value_def` of `value`.
struct ForwardRef {
    at: Span,
    referred: SymbolId,
    referred_def: TNodeId,
    value: SymbolId,
    value_def: TNodeId,
}

/// One check of a typed unit for references in a block that reach over a value definition to a
/// later definition, as `x` in `{ def f = x; val y = f; val x = 1 }`.
pub struct ForwardRefs<'a> {
    tpd: &'a Tpd,
    /// The blocks around the tree being checked, innermost last.
    levels: Vec<Level>,
    /// The forward references found.
    errors: Vec<ForwardRef>,
    /// The body of the constructor being checked.
    ctor_rhs: Option<TNodeId>,
    /// The forward references from self constructor calls found.
    self_call_errors: Vec<Span>,
}

impl Typer<'_> {
    /// Reports each forward reference in unit `root` that extends over a value definition.
    pub fn check_forward_refs(&mut self, root: TNodeId) {
        let mut check = ForwardRefs::new(&self.tpd);
        check.refs_in(self.u, root);
        let ForwardRefs { errors, self_call_errors, .. } = check;
        for e in errors {
            let referred_line = (e.referred != e.value).then(|| self.line_of(e.referred_def));
            let (referred, value) = (&self.u.symbol(e.referred).name, &self.u.symbol(e.value).name);
            let msg =
                super::errors::forward_reference(referred, referred_line, value, self.line_of(e.value_def));
            self.error_at(e.at, msg);
        }
        for at in self_call_errors {
            self.error_at(at, "forward reference not allowed from self constructor invocation");
        }
    }

    /// Determines the 1-based line of the point of typed tree `t` in its source file, 0 if unknown.
    fn line_of(&self, t: TNodeId) -> usize {
        let at = self.tpd.span(t).in_own_source().without_inlined_call();
        let start = self.files.start(self.file_of(at));
        self.ast.line(at.point(), start).unwrap_or(0)
    }
}

impl<'a> ForwardRefs<'a> {
    /// Starts a check of the trees of `tpd`.
    fn new(tpd: &'a Tpd) -> Self {
        ForwardRefs {
            tpd,
            levels: Vec::new(),
            errors: Vec::new(),
            ctor_rhs: None,
            self_call_errors: Vec::new(),
        }
    }

    /// Checks tree `t` and its subtrees.
    fn refs_in(&mut self, u: &mut Universe, t: TNodeId) {
        let tpd = self.tpd;
        let sym = tpd.sym(t);
        match *tpd.tree(t) {
            T::Block { stats, expr } => {
                let stats = tpd.items(stats);
                let defs = stats.iter().enumerate().filter_map(|(i, &s)| self.member_def(s).map(|d| (d, i)));
                self.levels.push(Level { index: defs.collect(), stats: stats.to_vec(), max: None });
                for (i, &s) in stats.iter().chain([&expr]).enumerate() {
                    self.refs_in(u, s);
                    if i == 0 && self.ctor_rhs == Some(t) {
                        self.check_self_call();
                    }
                }
                self.levels.pop();
                return;
            }
            T::Inlined { bindings, expansion, .. } => {
                for &b in tpd.items(bindings).iter().chain([&expansion]) {
                    self.refs_in(u, b);
                }
                return;
            }
            _ if tpd.is_type_tree(t) => return,
            T::Import { .. } => return,
            T::DefDef { rhs: Some(rhs), .. } if sym.is_some_and(|s| u.is_constructor(s)) => {
                self.ctor_rhs = Some(rhs)
            }
            T::Ident { .. } => sym.into_iter().for_each(|s| self.enter_reference(s, t)),
            T::New { tpt } => {
                let Some(tpe) = tpd.get(tpt).tpe else { return };
                let class = u.class_symbol(tpe);
                let mut refs: Vec<SymbolId> = class.into_iter().collect();
                let tpe = u.dealias(tpe);
                u.for_each_part(tpe, &mut |u, part| {
                    refs.extend(u.sym_of(part).filter(|&s| u.symbol(s).kind.is_term()));
                });
                refs.extend(class.map(|c| self.sum_mirror_children(u, c)).unwrap_or_default());
                refs.into_iter().for_each(|s| self.enter_reference(s, t));
                return;
            }
            _ => {}
        }
        for c in tpd.children(t) {
            self.refs_in(u, c);
        }
        if let (T::ValDef { .. }, Some(s)) = (tpd.tree(t), sym)
            && !u.symbol(s).flags.has(LAZY)
            && !u.is_module(s)
            && let Some(level) = self.levels.iter().rev().find(|l| l.index.contains_key(&s))
            && let Some((max, span, referred)) = level.max
            && level.index[&s] <= max
        {
            let referred_def = level.stats[max];
            self.errors.push(ForwardRef { at: span, referred, referred_def, value: s, value_def: t });
        }
    }

    /// The children of the sealed class that `class` is the anonymous sum mirror of, which the
    /// cases of its `ordinal` refer to (dotty's `ordinalBody`): objects and classes without type
    /// parameters, as `K2` in `case _: K2`, not `K2[A]`, matched as `K2[?]`; none for another class.
    fn sum_mirror_children(&self, u: &mut Universe, class: SymbolId) -> Vec<SymbolId> {
        if self.tpd.anon_mirror(class) != Some(AnonMirror::Sum) {
            return Vec::new();
        }
        let mono = u.decls_named(class, MIRRORED_MONO_TYPE).first().copied();
        let sealed = mono.and_then(|m| u.alias_of(m)).and_then(|t| u.class_symbol(t));
        let children = sealed.and_then(|s| u.queried_children(s)).unwrap_or_default();
        children.into_iter().filter(|&c| u.type_params(c).is_empty()).collect()
    }

    /// The symbol `stat` defines if it is a member definition.
    fn member_def(&self, stat: TNodeId) -> Option<SymbolId> {
        matches!(self.tpd.tree(stat), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. })
            .then(|| self.tpd.sym(stat))
            .flatten()
    }

    /// Records a reference from the self constructor call, the first statement of the innermost
    /// block, to a later definition of that block (the check of dotty's `checkSelfConstructorCall`).
    fn check_self_call(&mut self) {
        if let Some(&Level { max: Some((max, span, _)), .. }) = self.levels.last()
            && max > 0
        {
            self.self_call_errors.push(span);
        }
    }

    /// Records the reference `t` to `s` in the innermost block defining `s`.
    fn enter_reference(&mut self, s: SymbolId, t: TNodeId) {
        let Some(level) = self.levels.iter_mut().rev().find(|l| l.index.contains_key(&s)) else { return };
        let idx = level.index[&s];
        if level.max.is_none_or(|(max, ..)| max < idx) {
            level.max = Some((idx, self.tpd.span(t), s));
        }
    }
}
