// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/VarianceChecker.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Variance checks of the definitions of classes (dotty's `VarianceChecker` as `PostTyper` runs
//! it).

mod lambdas;
mod messages;

use super::Typer;
use super::variance_ops::{Checked, Misplaced, VarianceOps, is_unchecked_variance};
use crate::tpd::{TNodeId, Tpd, Tree as T};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use syntax::ast::flags as f;
use tasty::{Binder, Kind, SymbolId, Type, TypeId};

/// The variances learnt while typing a unit.
#[derive(Default)]
pub struct Variances {
    /// The private variables assigned other than through their owner's `this` (dotty's
    /// `AssignedNonLocally`).
    assigned_non_locally: FxHashSet<SymbolId>,
    /// The variances of the parameters of each alias's type lambda, once asked for; all +1 while
    /// they are computed.
    pub aliases: FxHashMap<Binder, Vec<i8>>,
}

/// One variance check of a typed unit: it finds each definition in a class whose type mentions a
/// type parameter of the class where its variance does not allow it, as `def f(a: A)` in
/// `class C[+A]`, and each type lambda whose body breaks the variances of its parameters, as
/// `type F[+X] = X => Int`.
pub struct VarianceCheck<'a> {
    tpd: &'a Tpd,
    /// The private variables assigned other than through their owner's `this`.
    assigned_non_locally: &'a FxHashSet<SymbolId>,
    /// The errors found, with dotty's messages.
    errors: Vec<(Span, String)>,
    /// The definitions whose check does not end, with what is not supported.
    refused: Vec<(Span, &'static str)>,
}

/// Names what is not supported where a check found `m`, a check that does not end.
fn refusal(m: &Misplaced) -> Option<&'static str> {
    match m {
        Misplaced::Cyclic => Some("variance check of an alias expanding to itself"),
        Misplaced::TooDeep => Some("variance check of a type nested too deep"),
        Misplaced::Class(..) | Misplaced::Lambda(..) => None,
    }
}

impl Typer<'_> {
    /// Reports each definition of a class in unit `root` whose type has a type parameter where
    /// its variance does not allow it, and each type lambda with variances its body breaks;
    /// refuses a definition whose check does not end, as dotty's recurses without end.
    pub fn check_variances(&mut self, root: TNodeId) {
        let aliases = &mut self.variances.aliases;
        let mut ops = VarianceOps { u: self.u, syms: &self.syms, aliases, followed: Vec::new() };
        let mut check = VarianceCheck::new(&self.tpd, &self.variances.assigned_non_locally);
        check.variances_in(&mut ops, root);
        let (errors, refused) = (check.errors, check.refused);
        for (span, msg) in errors {
            self.error_at(span, msg);
        }
        for (span, what) in refused {
            self.unsupported_at(span, what);
        }
    }

    /// Records variable `var`, assigned through `lhs`, as assigned other than through its
    /// owner's `this` if it is private but not local (dotty's `AssignedNonLocally`).
    pub fn note_assignment(&mut self, var: SymbolId, lhs: TNodeId) {
        let flags = self.syms.flags_of(var);
        if !flags.is(f::PRIVATE) || flags.is(f::LOCAL) {
            return;
        }
        let T::Select { qualifier, .. } = *self.tpd.tree(lhs) else { return };
        let prefix = self.tpd.tpe(qualifier);
        let Some(owner) = self.u.symbol(var).owner else { return };
        if !self.is_privileged_prefix(prefix, owner) {
            self.variances.assigned_non_locally.insert(var);
        }
    }
}

impl<'a> VarianceCheck<'a> {
    /// Starts a check of the trees of `tpd`, in which the variables `assigned_non_locally` are
    /// assigned other than through their owner's `this`.
    fn new(tpd: &'a Tpd, assigned_non_locally: &'a FxHashSet<SymbolId>) -> Self {
        VarianceCheck { tpd, assigned_non_locally, errors: Vec::new(), refused: Vec::new() }
    }

    /// Checks the class and type definitions in tree `t` and its subtrees.
    fn variances_in(&mut self, ops: &mut VarianceOps, t: TNodeId) {
        if self.tpd.is_type_tree(t) {
            return;
        }
        let tpd = self.tpd;
        if let T::TypeDef { rhs, .. } = *tpd.tree(t) {
            match *tpd.tree(rhs) {
                T::Template { constr, body, .. } => {
                    self.check_def_variance(ops, t);
                    for &m in std::iter::once(&constr).chain(tpd.items(body)) {
                        if !self.is_class_def(m) {
                            self.check_def_variance(ops, m);
                        }
                    }
                }
                _ => self.check_lambda_variances(ops, t),
            }
        }
        for c in tpd.traversed(t) {
            self.variances_in(ops, c);
        }
    }

    fn is_class_def(&self, t: TNodeId) -> bool {
        matches!(*self.tpd.tree(t), T::TypeDef { rhs, .. } if matches!(self.tpd.tree(rhs), T::Template { .. }))
    }

    /// Checks definition `t` and, of a method, its parameters (dotty's `Traverser.traverse`).
    fn check_def_variance(&mut self, ops: &mut VarianceOps, t: TNodeId) {
        let Some(sym) = self.tpd.sym(t) else { return };
        let flags = ops.syms.flags_of(sym);
        let owner = ops.u.symbol(sym).owner;
        let skip = ops.u.symbol(sym).name.starts_with("inline$")
            || flags.is_all_of(f::LOCAL_PARAM_ACCESSOR)
            || ops.u.symbol(sym).kind == Kind::TypeParam && owner.is_some_and(|o| ops.u.is_class(o));
        if skip {
            return;
        }
        let tpd = self.tpd;
        match *tpd.tree(t) {
            T::TypeDef { .. } | T::ValDef { .. } => self.check_sym_variance(ops, sym, t),
            T::DefDef { paramss, .. } => {
                self.check_sym_variance(ops, sym, t);
                for &p in tpd.clause_items(paramss).iter().flat_map(|&l| tpd.items(l)) {
                    self.check_def_variance(ops, p);
                }
            }
            _ => {}
        }
    }

    /// Checks the type of `sym`, defined by `t` (dotty's `checkVariance`).
    fn check_sym_variance(&mut self, ops: &mut VarianceOps, sym: SymbolId, t: TNodeId) {
        let flags = ops.syms.flags_of(sym);
        let local = flags.is_all_of(f::PRIVATE_LOCAL)
            || flags.is(f::PRIVATE) && !self.assigned_non_locally.contains(&sym);
        let kind = ops.u.symbol(sym).kind;
        let variance = if flags.is(f::MUTABLE) && kind != Kind::Def && !local { 0 } else { 1 };
        let checked = Checked::Definition(sym);
        let unchecked = if kind == Kind::Class { self.unchecked_parents(ops, t) } else { Vec::new() };
        let found = match kind {
            Kind::Class => {
                let parents = ops.u.parents(sym).into_iter().filter(|p| !unchecked.contains(p));
                parents.collect::<Vec<_>>().into_iter().find_map(|p| ops.misplaced(checked, p, 1, 0))
            }
            _ => {
                let mut info = ops.u.info(sym);
                while let Type::Method { result, .. } | Type::Poly { result, .. } = *ops.u.ty(info) {
                    info = result;
                }
                ops.misplaced(checked, info, variance, 0)
            }
        };
        if let Some(what) = found.as_ref().and_then(refusal) {
            return self.refused.push((self.tpd.span(t), what));
        }
        let Some(Misplaced::Class(tvar, required)) = found else { return };
        let msg = messages::variance_message(ops, sym, tvar, required, &unchecked);
        self.errors.push((self.tpd.span(t), msg));
    }

    /// The parent types of class definition `t` annotated `@uncheckedVariance`.
    fn unchecked_parents(&self, ops: &mut VarianceOps, t: TNodeId) -> Vec<TypeId> {
        let T::TypeDef { rhs, .. } = *self.tpd.tree(t) else { return Vec::new() };
        let T::Template { parents, .. } = *self.tpd.tree(rhs) else { return Vec::new() };
        let mut out = Vec::new();
        for &(mut p) in self.tpd.items(parents) {
            while let T::Apply { fun: q, .. }
            | T::TypeApply { fun: q, .. }
            | T::Select { qualifier: q, .. }
            | T::New { tpt: q } = *self.tpd.tree(p)
            {
                p = q;
            }
            if let Some((inner, annot)) = ops.u.annotated(self.tpd.tpe(p))
                && is_unchecked_variance(ops.u, annot)
            {
                out.push(ops.u.dealias(inner));
            }
        }
        out
    }
}
