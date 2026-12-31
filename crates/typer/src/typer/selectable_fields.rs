// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Selections of the fields a `Selectable`'s `Fields` type member names (dotty's
//! `typedSelectWithAdapt` for `Fields`).

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, TName};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// `qual.selectDynamic("name")`, cast to the field's type unless it conforms, if `qual`'s
    /// type `pre` derives from `Selectable` and its `Fields`, a named tuple type, has a field
    /// `name`; `None` otherwise.
    pub fn selectable_field(
        &mut self,
        id: NodeId,
        (qual, pre): (TNodeId, TypeId),
        name: TName,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        if name.is_type || self.dynamic.lhs == Some(id) {
            return None;
        }
        let selectable = self.resolve_full_name(crate::defn::SELECTABLE, true)?;
        let mut widened = self.u.widen(pre);
        while let Type::Refined(parent, ..) | Type::Rec(_, parent) = *self.u.ty(widened) {
            widened = parent;
        }
        let class = self.u.class_symbol(widened)?;
        if !self.u.derives_from(class, selectable) {
            return None;
        }
        let fields = self.type_members(pre, "Fields").into_iter().find(|&s| self.u.is_type_symbol(s))?;
        let pre = match super::stability::is_stable_path(self.u, pre) {
            true => pre,
            false => {
                let qual_tpe = self.tpd.tpe(qual);
                self.u.fresh_skolem(qual_tpe)
            }
        };
        let fields = self.u.intern_type(Type::Sym(Some(pre), fields));
        let text = self.text(name.name).to_owned();
        let field = self.completing_types(|t| t.type_of_field(fields, &text))?;
        let span = self.ast.span(id);
        let (fun, literal) = self.structural_fun(qual, names::nme::SELECT_DYNAMIC, &text, span);
        let (apply, _) = self.applied(fun, &[literal]);
        let call = self.typed(apply, Pt::Any, ctx);
        let tpe = self.tpd.tpe(call);
        let result = if self.is_error(call) || self.conforms_completing(tpe, field) {
            call
        } else {
            self.cast_to_captured(call, field).unwrap_or_else(|what| self.unsupported(id, what))
        };
        self.tpd.get_mut(result).span = span;
        Some(result)
    }

    /// Determines the type of the field `name` of `fields`, a `Fields` type; `None` if it is no named
    /// tuple type with that field.
    fn type_of_field(&mut self, fields: TypeId, name: &str) -> Option<TypeId> {
        let fields = self.types().widen_dealias(fields);
        let fields = self.with_case_fields(fields);
        let fields = super::simplify::fully_simplified(self.u, fields);
        let (names, values) = self.derived_named_tuple_parts(fields)?;
        let field = values[names.iter().position(|n| *n == name)?];
        Some(self.match_alias_reduced(field))
    }

    /// Reduces `field`, an applied alias whose right-hand side is a match type, to that match
    /// type's reduction, as `Child[Int]` for `type Child[X] = T match { … }`; `field` otherwise,
    /// also if the match type does not reduce (dotty's `appliedTo` on an alias of a type lambda,
    /// then `normalized`).
    fn match_alias_reduced(&mut self, field: TypeId) -> TypeId {
        if !matches!(*self.u.ty(field), Type::Applied(..)) {
            return field;
        }
        let dealiased = self.u.dealias(field);
        if !matches!(*self.u.ty(dealiased), Type::Match { .. }) {
            return field;
        }
        let reduced = super::simplify::fully_simplified(self.u, dealiased);
        match *self.u.ty(reduced) {
            Type::Match { .. } => field,
            _ => reduced,
        }
    }
}
