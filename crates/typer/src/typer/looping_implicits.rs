// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckLoopingImplicits.scala
//! The warning on a given, implicit, lazy or extension definition that calls itself where it is
//! surely evaluated.

use super::Typer;
use crate::tpd::{self, TNodeId, Tree as T, Walk};
use names::nme;
use tasty::tags::{EXTENSION, GIVEN, IMPLICIT, LAZY};
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Warns at the right-hand side of each given, implicit, lazy or extension definition under
    /// `root`, or `apply` of a given object, that refers to the definition itself outside a
    /// by-name argument, a branch, a case or a loop body, as `implicit def a: Int = a` (dotty's
    /// `CheckLoopingImplicits`).
    pub fn check_looping_implicits(&mut self, root: TNodeId) {
        let mut defs = Vec::new();
        let mut enter = |tpd: &mut tpd::Tpd, n: TNodeId, _: SymbolId| {
            let written = tpd.span(n).is_source_derived();
            if let T::ValDef { rhs: Some(rhs), .. } | T::DefDef { rhs: Some(rhs), .. } = *tpd.tree(n)
                && written
            {
                defs.extend(tpd.sym(n).map(|s| (s, rhs)));
            }
            Walk::Children
        };
        let owner = self.u.root();
        tpd::traverse(&mut self.tpd, root, owner, &mut enter);
        for (sym, rhs) in defs {
            if self.may_loop(sym) && self.calls_itself(sym, rhs) {
                let span = self.tpd.span(rhs);
                if span.exists() {
                    self.diags.warning_at(
                        span.start(),
                        span.end(),
                        span.point(),
                        "Infinite loop in function body",
                    );
                }
            }
        }
    }

    /// Whether `sym` is a given, implicit, lazy or extension definition, or the `apply` of an
    /// object that is a given or implicit.
    fn may_loop(&mut self, sym: SymbolId) -> bool {
        let flags = self.u.symbol(sym).flags;
        if [GIVEN, IMPLICIT, LAZY, EXTENSION].into_iter().any(|f| flags.has(f))
            || self.syms.flags_of(sym).is(syntax::ast::flags::LAZY)
        {
            return true;
        }
        let Some(owner) = self.u.symbol(sym).owner.filter(|&o| self.u.is_module_class(o)) else {
            return false;
        };
        let module = self.u.source_module(owner);
        self.u.symbol(sym).name == nme::APPLY
            && module
                .is_some_and(|m| self.u.symbol(m).flags.has(GIVEN) || self.u.symbol(m).flags.has(IMPLICIT))
    }

    /// Whether `t`, surely evaluated, refers to `sym` (dotty's `checkNotLooping`).
    fn calls_itself(&mut self, sym: SymbolId, t: TNodeId) -> bool {
        let items = |s: &Self, l| s.tpd.items(l).to_vec();
        match *self.tpd.tree(t) {
            T::Ident { .. } => self.tpd.sym(t) == Some(sym),
            T::Select { qualifier, .. } => self.tpd.sym(t) == Some(sym) || self.calls_itself(sym, qualifier),
            T::Apply { fun, args } => {
                self.calls_itself(sym, fun) || self.strict_args_call(sym, fun, &items(self, args))
            }
            T::TypeApply { fun, .. } => self.calls_itself(sym, fun),
            T::Block { stats, expr } => {
                items(self, stats).into_iter().any(|s| self.calls_itself(sym, s))
                    || self.calls_itself(sym, expr)
            }
            T::Inlined { bindings, expansion, .. } => {
                items(self, bindings).into_iter().any(|b| self.calls_itself(sym, b))
                    || self.calls_itself(sym, expansion)
            }
            T::Typed { expr, .. } | T::Labeled { expr } | T::Return { expr, .. } => {
                self.calls_itself(sym, expr)
            }
            T::Assign { lhs, rhs } => self.calls_itself(sym, lhs) || self.calls_itself(sym, rhs),
            T::If { cond, .. } | T::WhileDo { cond, .. } => self.calls_itself(sym, cond),
            T::Match { selector, .. } => selector.is_some_and(|s| self.calls_itself(sym, s)),
            T::Try { expr, finalizer, .. } => {
                self.calls_itself(sym, expr) || finalizer.is_some_and(|f| self.calls_itself(sym, f))
            }
            T::SeqLiteral { elems, .. } => items(self, elems).into_iter().any(|e| self.calls_itself(sym, e)),
            T::ValDef { rhs: Some(rhs), .. } => {
                let lazy = self.tpd.sym(t).is_some_and(|s| self.u.symbol(s).flags.has(LAZY));
                !lazy && self.calls_itself(sym, rhs)
            }
            _ => false,
        }
    }

    /// Whether an argument in `args` of `fun` refers to `sym`, but one of a by-name parameter or of
    /// `Boolean`'s `&&` and `||`.
    fn strict_args_call(&mut self, sym: SymbolId, fun: TNodeId, args: &[TNodeId]) -> bool {
        let boolean = self.defn.boolean(self.u).ok();
        if let Some(f) = self.tpd.sym(fun)
            && self.u.symbol(f).owner == boolean
            && matches!(self.u.symbol(f).name.as_str(), nme::ZAND | nme::ZOR)
        {
            return false;
        }
        let tpe = self.tpd.tpe(fun);
        let info = self.u.widen(tpe);
        let Type::Method { params, .. } = *self.u.ty(info) else { return false };
        let formals: Vec<TypeId> = self.u.params_of(params).iter().map(|&(_, p)| p).collect();
        let strict = args.iter().zip(formals).filter(|&(_, p)| self.u.by_name(p).is_none());
        let strict: Vec<TNodeId> = strict.map(|(&a, _)| a).collect();
        strict.into_iter().any(|a| self.calls_itself(sym, a))
    }
}
