// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The definitions and pattern variables that may be reported, recorded on the trees as typed
//! (dotty's `prepareForValDef`, `prepareForDefDef`, `transformTypeDef`, `RefInfos.register`).

use super::members::user_symbol;
use super::trivial::{is_unconsuming, is_undefined};
use super::{CheckUnused, Def};
use crate::Typer;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use rustc_hash::FxHashSet;
use syntax::ast::flags as f;
use syntax::ast::{Attrs, Span};
use tasty::{NameKind, SymbolId, Type};

impl CheckUnused {
    /// Records definition `t` of `s` to report if unused: a value or method with a body, a type
    /// that is no type parameter, outside inline methods; a method whose body is trivial (`???`,
    /// a literal, `{}`) or a default getter gets its parameters skipped.
    pub fn register_definition(&mut self, typer: &mut Typer, t: TNodeId, s: SymbolId) {
        let flags = typer.syms.flags_of(s);
        let (rhs, tpt) = match *typer.tpd.tree(t) {
            T::ValDef { rhs, tpt, .. } => (rhs, Some(tpt)),
            T::DefDef { rhs, tpt, .. } => (rhs, Some(tpt)),
            _ => (None, None),
        };
        if let T::DefDef { .. } = typer.tpd.tree(t) {
            let trivial = flags.is(f::DEFERRED) || rhs.is_none_or(|r| is_unconsuming(typer, r));
            let nontrivial = typer.u.is_constructor(s) || is_anonymous_function(typer, s);
            let default = matches!(typer.u.symbol(s).name_kind, NameKind::DefaultGetter(_));
            if !nontrivial && trivial || default {
                self.skip.insert(s);
            }
        }
        if let (Some(rhs), Some(tpt)) = (rhs, tpt) {
            self.relax(typer, rhs, tpt);
        }
        let registered = match typer.tpd.tree(t) {
            T::TypeDef { .. } => !flags.is(f::PARAM),
            T::DefDef { .. } if flags.is(f::INLINE) || flags.is_all_of(f::ACCESSOR.or(f::MUTABLE)) => false,
            T::DefDef { .. } => {
                rhs.is_some() && !flags.is(f::DEFERRED) && !rhs.is_some_and(|r| is_undefined(typer, r))
            }
            _ => {
                (rhs.is_some() || flags.is(f::PARAM))
                    && !flags.is(f::DEFERRED)
                    && !rhs.is_some_and(|r| is_undefined(typer, r))
            }
        };
        if registered && self.registering {
            self.register(typer, t, s);
        }
    }

    /// Records named definition `t` of `s` as a definition or, made of a pattern, a pattern
    /// variable; none for a wildcard, an object's value (its class stands for it) or code of an
    /// inline expansion (dotty's `RefInfos.register`).
    fn register(&mut self, typer: &mut Typer, t: TNodeId, s: SymbolId) {
        let span = typer.tpd.span(t);
        if !is_own_source(span) || !self.is_user_code(span) {
            return;
        }
        let name = typer.u.symbol(s).name.clone();
        let derived = typer.u.symbol(s).name_kind != NameKind::Simple;
        if self.pattern_vars.contains(&s) {
            if !derived {
                self.pats.push(Def { sym: s, span: name_span(span, &name) });
            }
            return;
        }
        if name == nme::WILDCARD || derived && name.starts_with('_') || typer.u.is_module(s) {
            return;
        }
        let sym = user_symbol(typer, s);
        if self.quiet.contains(&t) {
            self.nowarn.insert(sym);
        }
        let shown = typer.u.symbol(sym).name.clone();
        self.defs.push(Def { sym, span: name_span(span, &shown) });
    }

    /// Records pattern variable `t` of `s` to report if unused, but a wildcard's or a derived
    /// name's (dotty's `RefInfos.register` of a `Bind`).
    pub fn register_bind(&mut self, typer: &mut Typer, t: TNodeId, s: SymbolId) {
        let span = typer.tpd.span(t);
        let sym = typer.u.symbol(s);
        if !self.registering || !is_own_source(span) || !self.is_user_code(span) {
            return;
        }
        if sym.name_kind != NameKind::Simple || sym.name == nme::WILDCARD || !sym.is_term() {
            return;
        }
        let name = sym.name.clone();
        if self.quiet.contains(&t) {
            self.nowarn.insert(s);
        }
        self.pats.push(Def { sym: s, span: name_span(span, &name) });
    }

    /// Quiets the definitions in `rhs` named as a refinement of the type of `tpt`: the members of
    /// an anonymous class a refinement type makes visible (dotty's `relax`).
    fn relax(&mut self, typer: &mut Typer, rhs: TNodeId, tpt: TNodeId) {
        let Some(mut tpe) = typer.tpd.get(tpt).tpe else { return };
        let mut names = Vec::new();
        while let Type::Refined(parent, name, _) = *typer.u.ty(tpe) {
            names.push(typer.u.name(name).to_owned());
            tpe = parent;
        }
        if names.is_empty() {
            return;
        }
        for d in typer.tpd.subtrees(rhs) {
            let named = match *typer.tpd.tree(d) {
                T::ValDef { name, .. } | T::DefDef { name, .. } | T::TypeDef { name, .. } => name,
                _ => continue,
            };
            if names.iter().any(|n| n == typer.text(named.name)) {
                self.quiet.insert(d);
            }
        }
    }
}

/// Whether a definition at `span` was written in the source file checked.
fn is_own_source(span: Span) -> bool {
    span.is_source_derived() && !span.is_in_other_source() && !span.is_inlined_call()
}

/// The span of name `name` of a definition at `span`, from its point.
fn name_span(span: Span, name: &str) -> Span {
    let start = span.point();
    Span::new(start, start + name.len() as u32, start)
}

/// Collects the definitions of the unit made of a pattern, as `a` in `val (a, b) = p` or a
/// generator's `x <- xs` (dotty's `PatternVar`).
pub fn pattern_vars(typer: &Typer) -> FxHashSet<SymbolId> {
    let trees = typer.syms.by_tree.iter().map(|(&n, &s)| (s, n));
    let trees =
        trees.chain(typer.syms.def_trees.iter().chain(&typer.syms.param_trees).map(|(&s, &n)| (s, n)));
    trees.filter(|&(_, n)| typer.ast.get(n).attrs.contains(Attrs::PATTERN_VAR)).map(|(s, _)| s).collect()
}

/// Whether method `s` is an anonymous function.
pub fn is_anonymous_function(typer: &Typer, s: SymbolId) -> bool {
    typer.u.symbol(s).name.contains(nme::ANON_FUN)
}
