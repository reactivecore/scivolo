// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Synthesizer.scala
//! The expected types of the mirrors and the refined types they are cast to (dotty's
//! `checkFormal`, `mirrorCore`, `checkRefinement`).

use super::{MISSING, MirrorSynthesis};
use crate::defn::{MIRROR, MIRROR_PRODUCT, MIRROR_SUM};
use crate::typer::implicits::misfits::OTHER_ELEMENTS;
use crate::typer::small_tuples::tuple_class_args;
use crate::typer::type_ops::TypeOps;
use crate::typer::{Refusal, Typer};
use names::tpnme;
use tasty::{NameId, Type, TypeId, Universe};

/// The mirrors an expected type admits.
#[derive(Clone, Copy, PartialEq)]
pub enum MirrorKind {
    Any,
    Product,
    Sum,
}

/// An expected `Mirror` type and the `MirroredType` it refines.
#[derive(Clone, Copy)]
pub struct MirrorFormal {
    pub pt: TypeId,
    pub kind: MirrorKind,
    pub mirrored: TypeId,
}

/// The type members of a mirror's refined type besides its parent.
pub struct MirrorCore<'a> {
    pub parent: &'a str,
    pub mono: TypeId,
    pub label: &'a str,
    /// `MirroredElemTypes` and `MirroredElemLabels`.
    pub elems: Option<(TypeId, TypeId)>,
}

impl MirrorFormal {
    /// Recognizes an expected type such as `Mirror.Of[T]`, `Mirror.ProductOf[T]` or
    /// `Mirror.SumOf[T]`, with any further type members it asks for, and the type `T` it mirrors;
    /// `None` for any other expected type.
    pub fn of(u: &mut Universe, pt: TypeId) -> Option<MirrorFormal> {
        let mut t = u.dealias(pt);
        let mut mirrored = None;
        while let Type::Refined(parent, name, info) = *u.ty(t) {
            let info = match *u.ty(info) {
                Type::Method { .. } | Type::Poly { .. } | Type::ByName(_) => return None,
                Type::Alias(a) | Type::Bounds(a, _) => a,
                _ => info,
            };
            if u.name(name) == tpnme::MIRRORED_TYPE && mirrored.is_none() {
                mirrored = Some(info);
            }
            t = u.dealias(parent);
        }
        let base = u.class_symbol(t).map(|c| u.full_name(c));
        let kind = match base.as_deref()? {
            MIRROR => MirrorKind::Any,
            MIRROR_PRODUCT => MirrorKind::Product,
            MIRROR_SUM => MirrorKind::Sum,
            _ => return None,
        };
        Some(MirrorFormal { pt, kind, mirrored: mirrored? })
    }

    /// Determines the mono type and the element types of a mirror whose elements are `elems`. A
    /// mirror of a type constructor, such as `Mirror.Of[[X] =>> Box[X]]`, gets the constructor
    /// applied to the bounds of its parameters as mono type and its elements as a type lambda
    /// (dotty's `mkMirroredMonoType`).
    pub fn mono_and_elems(&self, u: &mut Universe, elems: TypeId) -> (TypeId, TypeId) {
        let Type::Lambda { binder, params, result } = *u.ty(self.mirrored) else {
            return (self.mirrored, elems);
        };
        let (names, bounds): (Vec<NameId>, Vec<TypeId>) = u.params_of(params).iter().copied().unzip();
        let mono = u.subst(result, binder, &names, &bounds);
        (mono, u.intern_type(Type::Lambda { binder, params, result: elems }))
    }

    /// Fails a mirror whose expected type asks for other element types or labels than `types`
    /// and `labels`, e.g. `Mirror.ProductOf[P] { type MirroredElemTypes = (Int, Int) }` for a
    /// `case class P(s: String)`, and keeps dotty's error for it in `History::mirror_mismatch`.
    pub fn check_elems(&self, t: &mut Typer<'_>, types: TypeId, labels: TypeId) -> Result<(), Refusal> {
        for (name, expected) in [(tpnme::MIRRORED_ELEM_TYPES, types), (tpnme::MIRRORED_ELEM_LABELS, labels)] {
            if let Some(actual) = mismatched_refinement(&mut t.types(), self.pt, name, expected) {
                let expected = shown_type(t, expected);
                let found = found_info(t, actual);
                t.history.mirror_mismatch =
                    Some(format!("{name} mismatch, expected: {expected}, found: {found}"));
                return Err(OTHER_ELEMENTS);
            }
        }
        Ok(())
    }
}

impl MirrorSynthesis {
    /// Builds the type the synthesized mirror is cast to: the mirror class of `core` with its
    /// mirrored type, mono type, label and, for a product or sum, its element types and labels,
    /// combined with the expected type. Fails for a product whose expected type asks for other
    /// elements; a sum's gets both types, as with dotty.
    pub fn mirror_type(self, t: &mut Typer<'_>, core: MirrorCore) -> Result<TypeId, Refusal> {
        let formal = self.formal;
        let parent = t.resolve_full_name(core.parent, true).ok_or(MISSING)?;
        let label = t.u.str_type(core.label);
        let mut members = vec![
            (tpnme::MIRRORED_MONO_TYPE, core.mono),
            (tpnme::MIRRORED_TYPE, formal.mirrored),
            (tpnme::MIRRORED_LABEL, label),
        ];
        if let Some((types, labels)) = core.elems {
            let fits = t.constraining(|t| formal.check_elems(t, types, labels).ok());
            if fits.is_none() && core.parent != MIRROR_SUM {
                return Err(OTHER_ELEMENTS);
            }
            members.extend([(tpnme::MIRRORED_ELEM_TYPES, types), (tpnme::MIRRORED_ELEM_LABELS, labels)]);
        }
        let mut tpe = crate::defn::type_ref(t.u, parent);
        for (name, member) in members {
            let alias = t.u.intern_type(Type::Alias(member));
            let name = t.u.intern_name(name);
            tpe = t.u.intern_type(Type::Refined(tpe, name, alias));
        }
        Ok(match t.u.is_subtype(tpe, formal.pt) {
            true => tpe,
            false => {
                let pt = t.u.dealias(formal.pt);
                t.u.intern_type(Type::And(pt, tpe))
            }
        })
    }
}

/// Determines the info of type member `name` that expected type `pt` asks for if `expected` does
/// not fit it (dotty's `checkRefinement`).
fn mismatched_refinement(ops: &mut TypeOps<'_>, pt: TypeId, name: &str, expected: TypeId) -> Option<TypeId> {
    let name = ops.u.intern_name(name);
    let info = ops.u.refinement_named(pt, name)?;
    let (lo, hi) = match *ops.u.ty(info) {
        Type::Alias(a) => (a, a),
        Type::Bounds(lo, hi) => (lo, hi),
        _ => (info, info),
    };
    (!(ops.conforms(lo, expected) && ops.conforms(expected, hi))).then_some(info)
}

/// Shows the found info `info` of a mismatched member and the full stop after it, its open
/// variables named by the type parameters they stand for and explained in a `where:` clause, as
/// ` = Elems.` and `where:    Elems is a type variable with constraint <: (Int, String)`.
fn found_info(t: &mut Typer<'_>, info: TypeId) -> String {
    let named = t.vars_by_origins(info).filter(|(_, named)| !named.is_empty());
    let Some((shown, named)) = named else { return format!("{}.", shown_info(t, info)) };
    match t.where_clause(&named) {
        Some(clause) => format!("{}.\n\n{clause}", shown_info(t, shown)),
        None => format!("{}.", shown_info(t, shown)),
    }
}

/// Shows type member info `info` as dotty does after the member's name: ` = (Int, Int)`,
/// ` <: Tuple`.
fn shown_info(t: &mut Typer<'_>, info: TypeId) -> String {
    match *t.u.ty(info) {
        Type::Alias(a) => format!(" = {}", shown_type(t, a)),
        Type::Bounds(lo, hi) => {
            let lo = (!t.u.is_nothing_ref(lo)).then(|| format!(" >: {}", shown_type(t, lo)));
            let hi = (!t.u.is_any(hi)).then(|| format!(" <: {}", shown_type(t, hi)));
            lo.unwrap_or_default() + &hi.unwrap_or_default()
        }
        _ => shown_type(t, info),
    }
}

/// Shows type `x` as dotty's message does, a tuple of labels by its constant types:
/// `(("x" : String), ("s" : String))`.
fn shown_type(t: &mut Typer<'_>, x: TypeId) -> String {
    let constant = |t: &Typer<'_>, e: TypeId| matches!(t.u.ty(e), Type::Str(_) | Type::Constant(..));
    let elems = tuple_class_args(t.u, x).or_else(|| t.tuple_elements(x));
    match elems.filter(|e| e.len() > 1 && e.iter().any(|&e| constant(t, e))) {
        Some(elems) => {
            format!("({})", elems.into_iter().map(|e| shown_type(t, e)).collect::<Vec<_>>().join(", "))
        }
        None => t.found_message_text(x).unwrap_or_else(|| t.u.show_user(x)),
    }
}
