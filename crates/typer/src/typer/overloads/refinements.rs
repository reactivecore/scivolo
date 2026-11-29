// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Applications of a term member that several refinements of a structural type declare, whose
//! alternatives dotty cannot tell apart: they all denote the outermost refinement.

use super::compatible::compatible;
use super::errors::method_text;
use super::poly_instances::typed_unmapped;
use super::shapes::{unblocked_all, unknown_param_function};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::errors::{ambiguous_overload, no_matching_overload};
use crate::typer::{Pt, Typer};
use syntax::ast::{NodeId, Tree};
use tasty::{NameId, Type, TypeId};

/// The note dotty adds to an ambiguous overload whose alternatives refinements introduce.
const REFINEMENT_NOTE: &str = "\n\nNote: Overloaded definitions introduced by refinements cannot be resolved";
/// Why overloaded refinements are not resolved outside an application to plain arguments.
const UNRESOLVED: &str = "overloaded structural refinement";

impl Typer<'_> {
    /// Reports selection `id` of term member `name` of `pre`, which several refinements of its
    /// widened type declare with different parameters, as `m.foo(23)` of
    /// `m: { def foo(s: String, i: Int): Int } { def foo(a: Int): Int }` (dotty's
    /// `resolveOverloaded` and `adaptOverloaded` on alternatives without symbols). Dotty's
    /// alternatives all denote the outermost refinement: applied to arguments it takes, the
    /// member is an `AmbiguousOverload` with dotty's note, else a `NoMatchingOverload`, each
    /// listing every refinement. Refused unapplied, with named, repeated or function arguments,
    /// and for polymorphic, parameterless or equally typed refinements. `None` if at most one
    /// refinement declares the member, or all with the same parameters.
    pub fn refinement_overload(&mut self, id: NodeId, pre: TypeId, name: NameId, pt: Pt) -> Option<TNodeId> {
        let alts = self.refinement_alternatives(pre, name);
        let params =
            |t: &Self, alt| t.u.method(alt).map(|m| m.params.iter().map(|&(_, p)| p).collect::<Vec<_>>());
        let first = params(self, *alts.first()?);
        if alts.iter().all(|&alt| params(self, alt) == first) {
            return None;
        }
        Some(match self.refinement_overload_error(id, &alts, pt) {
            Ok(error) => error,
            Err(what) => self.unsupported(id, what),
        })
    }

    /// The infos the refinements of `pre`'s widened type give term member `name`, the innermost
    /// first.
    fn refinement_alternatives(&mut self, pre: TypeId, name: NameId) -> Vec<TypeId> {
        let widened = self.u.widen(pre);
        let mut t = self.u.dealias(widened);
        let mut alts = Vec::new();
        loop {
            match *self.u.ty(t) {
                Type::Refined(parent, n, info) => {
                    if n == name && !matches!(self.u.ty(info), Type::Alias(_) | Type::Bounds(..)) {
                        alts.push(info);
                    }
                    t = parent;
                }
                Type::Rec(_, parent) => t = parent,
                _ => break,
            }
        }
        alts.reverse();
        alts
    }

    /// The error of applying refinements `alts` as `pt` expects; `Err` where it is refused.
    fn refinement_overload_error(
        &mut self,
        id: NodeId,
        alts: &[TypeId],
        pt: Pt,
    ) -> Result<TNodeId, &'static str> {
        let Pt::Fun(proto) = pt else { return Err(UNRESOLVED) };
        if self.protos[proto].using || self.protos[proto].dual.is_some() {
            return Err(UNRESOLVED);
        }
        let mut clauses: Vec<Vec<TypeId>> = Vec::new();
        for &alt in alts {
            let params: Vec<TypeId> =
                self.u.method(alt).ok_or(UNRESOLVED)?.params.iter().map(|&(_, p)| p).collect();
            if clauses.contains(&params) || params.iter().any(|&p| self.repeated_elem(p).is_some()) {
                return Err(UNRESOLVED);
            }
            clauses.push(params);
        }

        let (args, ctx) = (self.protos[proto].args.clone(), self.protos[proto].ctx);
        let mut arg_types = Vec::new();
        for a in args {
            if matches!(self.ast.tree(a), Tree::NamedArg { .. } | Tree::Typed { .. } | Tree::Assign { .. })
                || unknown_param_function(self, a).is_some()
                || self.is_sequence_arg(a)
            {
                return Err(UNRESOLVED);
            }
            let typed = typed_unmapped(self, unblocked_all(self.ast, a), Pt::Any, ctx);
            let tpe = self.tpd.tpe(typed);
            arg_types.push(self.zonk(tpe));
        }

        let outer = clauses.last().expect("two alternatives").clone();
        let applies = self.all_compatible(&arg_types, &outer, ctx)?;
        let mut types = Vec::new();
        for &alt in alts {
            types.push(method_text(self, alt).ok_or(UNRESOLVED)?);
        }
        let mut shown = Vec::new();
        for &a in &arg_types {
            shown.push(self.found_text(a).ok_or(UNRESOLVED)?);
        }
        let (located, args) = (format!("method {}", types[0]), format!("({})", shown.join(", ")));
        let msg = match applies {
            true => {
                let mut msg = ambiguous_overload(&located, &types, &args);
                msg.text.push_str(REFINEMENT_NOTE);
                msg
            }
            false => no_matching_overload(&located, &types, &args),
        };
        Ok(self.error(id, msg))
    }

    /// Checks whether arguments of types `args` fit parameters `params`, without implicit
    /// conversions or else with them (dotty's two rounds of `resolveOverloaded`); `Err` if
    /// undecided.
    fn all_compatible(&mut self, args: &[TypeId], params: &[TypeId], ctx: Ctx) -> Result<bool, &'static str> {
        if args.len() != params.len() {
            return Ok(false);
        }
        for views in [false, true] {
            let mut fits = true;
            for (&a, &p) in args.iter().zip(params) {
                fits &= compatible(self, a, p, views, ctx).ok_or(UNRESOLVED)?;
            }
            if fits {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
