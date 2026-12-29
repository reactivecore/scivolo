// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The arguments of `Select.overloaded` adapted to the parameters they are given for (dotty's
//! `typedArg` of `ApplyToTyped`).

use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::{Type, TypeId};
use typer::tpd::{TNodeId, Tree as T};

/// The refusal of an argument no later phase checks.
const MISMATCH: Refusal =
    Refusal::dotty_error("Select.overloaded with an argument that does not conform to its parameter");

/// The first clause of the method applied.
pub struct Clause {
    pub names: Vec<String>,
    pub formals: Vec<TypeId>,
    /// The element type of the last parameter, if it is repeated.
    pub repeated: Option<TypeId>,
}

impl Clause {
    /// Counts the parameters before the repeated one.
    pub fn single(&self) -> usize {
        self.formals.len() - usize::from(self.repeated.is_some())
    }
}

/// The arguments of an application by parameter, those of a repeated one from its index on;
/// `None` where a parameter has no argument.
pub type Ordered = Vec<Option<TNodeId>>;

impl Host {
    /// Reads the first clause of method type `info`; `None` for another type.
    pub fn first_clause(&mut self, info: TypeId) -> Option<Clause> {
        let Type::Method { params, .. } = *self.u.ty(info) else { return None };
        let params = self.u.params_of(params).to_vec();
        let names = params.iter().map(|&(n, _)| self.u.name(n).to_owned()).collect();
        let formals: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        let last = formals.last().map(|&p| self.u.by_name(p).unwrap_or(p));
        let repeated = last.and_then(|p| self.u.repeated_elem(p));
        Some(Clause { names, formals, repeated })
    }

    /// Adapts the arguments `ordered` of the parameters of `clause`: a literal converted to the
    /// number its parameter takes, a function value given the single abstract method type. One
    /// for each parameter, the elements of a repeated one packed unless they are one sequence
    /// `xs*`; refused to ask the typer about a function value.
    pub fn adapted_args(&mut self, clause: &Clause, ordered: &[Option<TNodeId>]) -> Fallible<Ordered> {
        let mut adapted = Vec::new();
        let (single, elems) = ordered.split_at(clause.single());
        for (&arg, &formal) in single.iter().zip(&clause.formals) {
            adapted.push(arg.map(|t| self.adapted(t, formal)).transpose()?);
        }

        let Some(elem) = clause.repeated else { return Ok(adapted) };
        let elems: Vec<TNodeId> = elems.iter().copied().flatten().collect();
        adapted.push(Some(match elems[..] {
            [one] if self.is_sequence(one) => one,
            _ => {
                let elems = elems.iter().map(|&t| match *self.tpd.tree(t) {
                    T::NamedArg { arg, .. } => arg,
                    _ => t,
                });
                let elems: Vec<TNodeId> = elems.collect();
                let elems: Fallible<Vec<TNodeId>> =
                    elems.into_iter().map(|t| self.adapted(t, elem)).collect();
                self.reflect().vararg(&elems?, elem)
            }
        }));
        Ok(adapted)
    }

    /// Checks that the adapted arguments `args` conform to the parameters of `clause` in a macro
    /// annotation, as `'{ () => 1 }` does not to a `Runnable`; the result of another macro is typed
    /// again.
    pub fn check_annotation_args(&mut self, clause: &Clause, args: &[Option<TNodeId>]) -> Fallible<()> {
        if !self.annotating {
            return Ok(());
        }
        for (&arg, &formal) in args.iter().zip(&clause.formals) {
            let Some(arg) = arg else { continue };
            let formal = self.u.by_name(formal).unwrap_or(formal);
            let tpe = self.tpd.tpe(arg);
            if !self.u.is_subtype(tpe, formal) {
                return Err(MISMATCH);
            }
        }
        Ok(())
    }

    /// Adapts argument `arg`, also a named one, to parameter type `formal`.
    fn adapted(&mut self, arg: TNodeId, formal: TypeId) -> Fallible<TNodeId> {
        if let T::NamedArg { name, arg: inner } = *self.tpd.tree(arg) {
            let adapted = self.adapted(inner, formal)?;
            if adapted == inner {
                return Ok(arg);
            }
            let (span, tpe) = (self.tpd.span(arg), self.tpd.get(adapted).tpe);
            return Ok(self.tpd.node(T::NamedArg { name, arg: adapted }, span, tpe, None));
        }
        let formal = self.u.by_name(formal).unwrap_or(formal);
        let is_function = match *self.tpd.tree(arg) {
            T::Block { expr, .. } => matches!(self.tpd.tree(expr), T::Closure { tpt: None, .. }),
            _ => return Ok(self.reflect().converted_literal(arg, formal)),
        };
        let function = self.tpd.tpe(arg);
        if !is_function || self.u.is_subtype(function, formal) {
            return Ok(arg);
        }
        let sam = self.answered_sam(function, formal)?;
        Ok(sam.map_or(arg, |parent| self.reflect().as_sam(arg, parent)))
    }

    /// Tells whether argument `t` is a sequence `xs*`.
    fn is_sequence(&mut self, t: TNodeId) -> bool {
        self.tpd.get(t).tpe.is_some_and(|tpe| self.u.repeated_elem(tpe).is_some())
    }
}
