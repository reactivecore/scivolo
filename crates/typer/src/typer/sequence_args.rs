// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Sequence arguments `xs*` passed to repeated parameters (dotty's `typedWildcardStarArgExpr`,
//! `translateParameterized`).

use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::defn::{ARRAY, IMMUTABLE_SEQ};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Tree};
use syntax::config::SourceVersion;
use tasty::{NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports sequence argument `a` of call `id` that is not the only argument of a repeated
    /// parameter, as of `f(1, xs*)` for `def f(xs: Any*)` or `g(xs*)` for `def g(x: Any)`, whose
    /// parameter has type `formal`; refuses the call if that is not known (dotty's `matchArgs`).
    pub fn misplaced_sequence_arg(&mut self, (id, a): (NodeId, NodeId), formal: Option<TypeId>) -> TNodeId {
        let Some(formal) = formal else { return self.unsupported(id, "sequence argument") };
        let formal = self.zonk(formal);
        let reason = match self.repeated_param_elem(formal) {
            Some(elem) => format!(
                "it is not the only argument to be passed to the corresponding repeated parameter {}*",
                self.u.show_user(elem)
            ),
            None => format!(
                "the corresponding parameter has type {} which is not a repeated parameter type",
                self.u.show_user(formal)
            ),
        };
        let at = self.ast.span(a);
        self.error_at(at, format!("Sequence argument type annotation `*` cannot be used here:\n{reason}"));
        self.error_tree(self.ast.span(id))
    }

    /// Types argument `a` without an expected type, a sequence argument `xs*` by `sequence_arg`.
    pub fn unexpected_arg(&mut self, a: NodeId, ctx: Ctx) -> TNodeId {
        match self.is_sequence_arg(a) {
            true => self.sequence_arg(a, None, ctx),
            false => self.typed(a, Pt::Any, ctx),
        }
    }

    /// `sequence_arg` of `a`, or `pre` if overload resolution typed it with elements of `elem`; cast
    /// to `<repeated>[elem]` if it conforms only by the bounds of a case or method body, as
    /// `a*.$asInstanceOf$[CharSequence*]` for a `List[T]` passed to `String.join` where `T` is `String`.
    pub fn pretyped_sequence_arg(
        &mut self,
        a: NodeId,
        pre: Option<TNodeId>,
        elem: TypeId,
        ctx: Ctx,
    ) -> TNodeId {
        let arg = match pre {
            None => self.sequence_arg(a, Some(elem), ctx),
            Some(pre) => match self.repeated_elem(self.tpd.tpe(pre)) {
                Some(e) if self.conforms(e, elem) => pre,
                _ => return self.unsupported(a, "sequence argument of an overload"),
            },
        };
        if self.is_error(arg) {
            return arg;
        }
        let formal = self.repeated_type(elem);
        self.gadt_adapted(arg, formal)
    }

    /// Sequence argument `a`, `xs*`, passed to a repeated parameter of element type `elem`:
    /// `xs` typed as a `Seq[elem] | Array[? <: elem]` (a `Seq[elem]` in a quote pattern), of
    /// unknown elements if no `elem`, ascribed `<repeated>[T]` with `T` its element type, as
    /// `<repeated>[Int | String]` for `xs` of `List[Int] | List[String]`; `null*` ascribed its own
    /// type `Null`; refuses a union or intersection of arrays, as `Array[Int] | Array[String]`.
    pub fn sequence_arg(&mut self, a: NodeId, elem: Option<TypeId>, ctx: Ctx) -> TNodeId {
        let (Some(seq_class), Some(array_class), &Tree::Typed { expr, tpt }) = (
            self.resolve_full_name(IMMUTABLE_SEQ, true),
            self.resolve_full_name(ARRAY, true),
            self.ast.tree(a),
        ) else {
            return self.unsupported(a, "sequence argument");
        };
        let (seq_elem, array_elem) = match elem {
            Some(elem) => (elem, self.u.intern_type(Type::Bounds(NOTHING, elem))),
            None => {
                let unknown = self.u.intern_type(Type::Wildcard(None));
                (unknown, unknown)
            }
        };
        let seq = crate::defn::type_ref(self.u, seq_class);
        let mut pt = self.u.intern_applied(seq, &[seq_elem]);
        if !ctx.mode.is(Mode::QUOTED_PATTERN) {
            let array = crate::defn::type_ref(self.u, array_class);
            let array = self.u.intern_applied(array, &[array_elem]);
            pt = self.u.union(pt, array, false);
        }
        let expr = self.typed(expr, Pt::Type(pt), ctx);
        if self.is_error(expr) {
            return expr;
        }
        let expr_tpe = self.tpd.tpe(expr);
        let b = self.u.defn();
        let widened = self.u.widen(expr_tpe);
        if self.u.class_symbol(widened).is_some_and(|c| c == b.null || c == b.nothing) {
            let tpt = self.type_tree(widened, self.ast.span(tpt), false);
            return self.tpd.node(T::Typed { expr, tpt }, self.ast.span(a), Some(widened), None);
        }
        let from = if self.u.base_type(widened, array_class).is_some() { array_class } else { seq_class };
        if from == array_class && self.is_compound_sequence(widened, array_class) {
            return self.unsupported(a, "sequence argument of a union or intersection of arrays");
        }
        let Some(arg) = self.sequence_elem(widened, from) else {
            return self.unsupported(a, "sequence argument");
        };
        let repeated = self.repeated_type(arg);
        let tpt = self.type_tree(repeated, self.ast.span(tpt), false);
        let simplified = self.simplified(repeated);
        self.tpd.node(T::Typed { expr, tpt }, self.ast.span(a), Some(simplified), None)
    }

    /// Checks whether `tpe`, its sides of a bottom type and those of an intersection that are no
    /// instance of class `array` dropped, is a union or intersection, as `Array[Int] | Array[String]`.
    fn is_compound_sequence(&mut self, tpe: TypeId, array: SymbolId) -> bool {
        let tpe = self.u.widen(tpe);
        let tpe = self.u.dealias(tpe);
        let ty = *self.u.ty(tpe);
        match ty {
            Type::Or(a, b, _) if self.is_bottom_type(a) => self.is_compound_sequence(b, array),
            Type::Or(a, b, _) if self.is_bottom_type(b) => self.is_compound_sequence(a, array),
            Type::And(a, b) if self.u.base_type(a, array).is_none() => self.is_compound_sequence(b, array),
            Type::And(a, b) if self.u.base_type(b, array).is_none() => self.is_compound_sequence(a, array),
            Type::Or(..) | Type::And(..) => true,
            _ => false,
        }
    }

    /// Finds the element type of sequence `tpe`, an instance of class `from`: that of each side
    /// of a union or intersection, a side of a bottom type dropped, `Nothing` of a side that is no
    /// instance of `from`, an argument's upper bound (dotty's `elemType` in
    /// `translateParameterized`); `None` if `tpe` is no instance of `from`.
    fn sequence_elem(&mut self, tpe: TypeId, from: SymbolId) -> Option<TypeId> {
        self.u.base_type(tpe, from)?;
        self.part_elem(tpe, from)
    }

    /// Finds the element type of part `tpe` of a sequence (`sequence_elem`).
    fn part_elem(&mut self, tpe: TypeId, from: SymbolId) -> Option<TypeId> {
        let tpe = self.u.widen(tpe);
        let tpe = self.u.dealias(tpe);
        let ty = *self.u.ty(tpe);
        match ty {
            Type::Or(a, b, _) if self.is_bottom_type(a) => self.part_elem(b, from),
            Type::Or(a, b, _) if self.is_bottom_type(b) => self.part_elem(a, from),
            Type::Or(a, b, soft) => {
                let (x, y) = (self.part_elem(a, from)?, self.part_elem(b, from)?);
                Some(if x == y { x } else { self.u.union(x, y, soft) })
            }
            Type::And(a, b) => {
                let (x, y) = (self.part_elem(a, from)?, self.part_elem(b, from)?);
                match self.source_version.is_at_least(SourceVersion::FUTURE_VERSION) {
                    _ if x == y => Some(x),
                    true => Some(self.u.union(x, y, false)),
                    false => Some(self.u.intern_type(Type::And(x, y))),
                }
            }
            _ => {
                let Some(base) = self.u.base_type(tpe, from) else { return Some(NOTHING) };
                let (_, args) = self.u.applied(base)?;
                Some(self.u.bounds(args[0]).map_or(args[0], |(_, hi)| hi))
            }
        }
    }
}
