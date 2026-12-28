// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! The extractor applied to the scrutinee and its implicit clauses, `unapply(x)(using …)`
//! (dotty's `typedUnApply` typing `unapplyFn(dummyArg)` and its `unapplyImplicits`).

use super::super::dependent_params::applied_result;
use super::super::refusal::Refusal;
use super::super::type_ops::TypeOps;
use super::super::{Pt, Typer};
use super::UnapplyPattern;
use super::extractor::{Extractor, MORE_PARAMETERS, MethodShape};
use super::fun::ERRONEOUS_EXTRACTOR;
use crate::ctx::Mode;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::constant::Constant;
use tasty::{SymbolId, Type, TypeId, Universe};

impl UnapplyPattern {
    /// Applies `extractor` to a value of the pattern's own type `own` and to the arguments the
    /// search finds for its implicit clauses after the scrutinee, as `unapply(x)(using Ord[T])`;
    /// the simplified result type, and those arguments in one list. Fails with
    /// `ERRONEOUS_EXTRACTOR` where the search of an argument reported an error; refuses lifted
    /// implicit arguments and further explicit parameter lists.
    pub fn applied_extractor(
        &self,
        t: &mut Typer<'_>,
        extractor: &Extractor,
        own: TypeId,
    ) -> Result<(TypeId, Vec<TNodeId>), Refusal> {
        let unapp = extractor.fun;
        let sym = t.tpd.sym(t.tpd.meth_part(unapp));
        let result = applied_unapply_result(&mut t.types(), sym, &extractor.method, own);
        let (result, implicits) = self.unapply_implicits(t, unapp, result, own)?;
        Ok((t.simplified(result), implicits))
    }

    /// Applies extractor `unapp`, applied to a value of type `own` with result type `result`, to
    /// the arguments the search finds for its implicit clauses; the result after them, and those
    /// arguments in one list.
    fn unapply_implicits(
        &self,
        t: &mut Typer<'_>,
        unapp: TNodeId,
        result: TypeId,
        own: TypeId,
    ) -> Result<(TypeId, Vec<TNodeId>), Refusal> {
        if t.u.method(result).is_none_or(|m| !m.implicit) {
            return Ok((result, Vec::new()));
        }

        let span = t.tpd.span(unapp);
        let dummy = t.build().literal(Constant::Null, span.end_pos());
        t.tpd.get_mut(dummy).tpe = Some(own);
        let mut app = t.build().apply(unapp, &[dummy], result, span);
        let mut implicits = Vec::new();
        loop {
            let applied = t.implicit_clause_applied(app, Pt::Any, self.ctx.with_mode(Mode::NONE))?;
            if t.is_error(applied) {
                t.unlisted_messages();
                return Err(ERRONEOUS_EXTRACTOR);
            }
            let T::Apply { fun, args } = *t.tpd.tree(applied) else {
                return Err(Refusal::gap("extractor with implicits"));
            };
            if fun != app {
                return Err(Refusal::gap("extractor with lifted implicit arguments"));
            }
            implicits.extend_from_slice(t.tpd.items(args));
            let tpe = t.tpd.tpe(applied);
            match *t.u.ty(tpe) {
                Type::Method { implicit: true, .. } => app = applied,
                Type::Method { .. } | Type::Poly { .. } => return Err(MORE_PARAMETERS),
                _ => return Ok((tpe, implicits)),
            }
        }
    }
}

/// Computes the result type of extractor method `sym` of method type `method` applied to a value
/// of type `own`: an intersection `(?1 : S) & T` with the skolem of an unstable `own` as `S & T`
/// simplified, type variables instantiated.
fn applied_unapply_result(
    t: &mut TypeOps<'_>,
    sym: Option<SymbolId>,
    method: &MethodShape,
    own: TypeId,
) -> TypeId {
    let names = [method.param];
    let applied = applied_result(t.u, method.result, (method.binder, &names), sym, &[own]);
    let skolem = |u: &Universe, x| match *u.ty(x) {
        Type::Skolem(_, w) => Some(w),
        _ => None,
    };
    let result = t.u.map_type(applied, &mut |u, part| {
        let Type::And(a, b) = *u.ty(part) else { return None };
        match (skolem(u, a), skolem(u, b)) {
            (Some(w), None) => Some(u.glb(w, b)),
            (None, Some(w)) => Some(u.glb(a, w)),
            _ => None,
        }
    });
    t.zonk(result)
}
