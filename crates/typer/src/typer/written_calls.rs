//! Calls whose type rests on their written type arguments, as `new Box[Int]`, `Box.of[Int](1)` or
//! quicklens's `Test1["foo"]("foo").modify["foo"](_.f)`.

use super::Typer;
use crate::tpd::{List, TNodeId, Tree as T};
use tasty::tags::{INLINE, TRANSPARENT};
use tasty::{Binder, Kind, SymbolId, Type, TypeId, Universe};

/// One application of a call's chain, innermost first.
#[derive(Clone, Copy)]
enum Clause {
    Types(List),
    Values(List),
}

impl Typer<'_> {
    /// Whether dotty gives call `t`, as `f[T](a)` or `q.f[T](a)(b)`, the type the typer does,
    /// whatever its expected type and its qualifier's: the method is a constructor of a concrete
    /// class, or the only member of its name with a settled type, also if inline but not
    /// transparent (dotty's typer expands only transparent calls, `Inlines.needsInlining`); each
    /// clause is applied, none implicit; each type argument is written, but those of an extension
    /// method's receiver that `is_forced_receiver` accepts; the call's type is fully defined.
    pub fn is_written_call(&mut self, t: TNodeId) -> bool {
        let (mut clauses, mut fun) = (Vec::new(), t);
        loop {
            let (f, clause) = match *self.tpd.tree(fun) {
                T::Apply { fun: f, args } => (f, Clause::Values(args)),
                T::TypeApply { fun: f, args } => (f, Clause::Types(args)),
                _ => break,
            };
            clauses.push(clause);
            fun = f;
        }
        clauses.reverse();
        let Some(m) = self.tpd.sym(fun) else { return false };
        if clauses.is_empty() || !self.is_called_member(fun, m) {
            return false;
        }

        self.complete(m);
        let mut info = self.u.info(m);
        for (i, &clause) in clauses.iter().enumerate() {
            match clause {
                Clause::Types(args) => {
                    let Type::Poly { result, .. } = *self.u.ty(info) else { return false };
                    let inferred = |t: &Self, a| matches!(t.tpd.tree(a), T::TypeTree { inferred: true });
                    let written = !self.tpd.items(args).iter().any(|&a| inferred(self, a));
                    if !written && !(i == 0 && self.is_forced_receiver(m, &clauses)) {
                        return false;
                    }
                    info = result;
                }
                Clause::Values(_) => {
                    let Some(clause) = self.u.method(info).filter(|c| !c.implicit) else { return false };
                    info = clause.result;
                }
            }
        }
        let applied = !matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. });
        let tpe = self.tpd.tpe(t);
        applied && self.types().is_fully_defined(tpe)
    }

    /// Whether `fun`, a reference to method `m`, selects the constructor of a concrete class or
    /// is a reference `is_only_member` accepts to a method that is not transparent.
    fn is_called_member(&mut self, fun: TNodeId, m: SymbolId) -> bool {
        match *self.tpd.tree(fun) {
            T::Select { qualifier, .. } if matches!(self.tpd.tree(qualifier), T::New { .. }) => {
                let class = self.tpd.tpe(qualifier);
                self.u.class_symbol(class).is_some_and(|c| self.is_concrete_class(c))
            }
            T::Ident { .. } | T::Select { .. } => {
                let sym = self.u.symbol(m);
                let transparent = sym.flags.has(INLINE) && sym.flags.has(TRANSPARENT);
                sym.kind == Kind::Def && !transparent && self.is_only_member(fun, m)
            }
            _ => false,
        }
    }

    /// Whether the inferred type argument of the receiver clause of extension method `m`, applied
    /// in `clauses`, is the receiver's widened type before dotty types the rest of the call:
    /// `extension [S](obj: S) def modify[A](path: S => A)` applied to a fixed receiver of a fully
    /// defined class type, not `Nothing` or `Null`, then to written type arguments, if any, and a
    /// closure without parameter types as first argument, of a parameter `S => ..`. dotty
    /// instantiates `S` to its lower bound to type the closure's parameter
    /// (`Typer.typedFunctionValue`, `isFullyDefined`, `Inferencing.instDecision`).
    fn is_forced_receiver(&mut self, m: SymbolId, clauses: &[Clause]) -> bool {
        let &[Clause::Types(targs), Clause::Values(recv), ref rest @ ..] = clauses else { return false };
        let next = match rest {
            [Clause::Types(_), Clause::Values(args), ..] | [Clause::Values(args), ..] => *args,
            _ => return false,
        };
        let (&[targ], &[recv], Some(&closure)) =
            (self.tpd.items(targs), self.tpd.items(recv), self.tpd.items(next).first())
        else {
            return false;
        };
        let info = self.u.info(m);
        let Type::Poly { binder, result, .. } = *self.u.ty(info) else { return false };
        let Some(receiver) = self.u.method(result).filter(|c| c.params.len() == 1) else { return false };
        let receiver_param = receiver.params[0].1;
        let mut later = receiver.result;
        if let [Clause::Types(_), ..] = rest {
            later = self.u.strip_poly(later);
        }
        let Some(first) = self.u.method(later).and_then(|c| c.params.first().map(|&(_, p)| p)) else {
            return false;
        };
        let closure_param = self.function_params(first).first().copied();

        let (tpe, recv_tpe) = (self.tpd.tpe(targ), self.tpd.tpe(recv));
        let widened = self.u.widen(recv_tpe);
        let (nothing, null) = (self.u.defn().nothing, self.u.defn().null);
        let class = self.types().direct_class(widened).is_some_and(|c| c != nothing && c != null);
        let same = self.types().frozen_conforms(tpe, widened) && self.types().frozen_conforms(widened, tpe);
        self.u.symbol(m).is_extension()
            && is_type_param(self.u, receiver_param, binder, m)
            && closure_param.is_some_and(|p| is_type_param(self.u, p, binder, m))
            && self.is_untyped_closure(closure)
            && class
            && same
            && self.types().is_fully_defined(widened)
            && self.is_fixed_qualifier(recv)
    }

    /// Whether `tree` is a closure `x => e` whose parameter types are not written.
    fn is_untyped_closure(&mut self, tree: TNodeId) -> bool {
        let T::Block { stats, expr } = *self.tpd.tree(tree) else { return false };
        let (T::Closure { tpt: None, .. }, &[def]) = (self.tpd.tree(expr), self.tpd.items(stats)) else {
            return false;
        };
        let T::DefDef { paramss, .. } = *self.tpd.tree(def) else { return false };
        let params: Vec<TNodeId> =
            self.tpd.clause_items(paramss).iter().flat_map(|&l| self.tpd.items(l)).copied().collect();
        !params.is_empty()
            && params.iter().all(|&p| {
                let T::ValDef { tpt, .. } = *self.tpd.tree(p) else { return false };
                let span = self.tpd.span(tpt);
                span.is_synthetic() || span.start() == span.end()
            })
    }
}

/// Whether `t` is a type parameter of method `m`, bound by `binder`.
pub fn is_type_param(u: &Universe, t: TypeId, binder: Binder, m: SymbolId) -> bool {
    u.param_ref(t).is_some_and(|(b, _)| b == binder)
        || matches!(*u.ty(t), Type::Sym(None, s)
            if u.symbol(s).kind == Kind::TypeParam && u.symbol(s).owner == Some(m))
}
