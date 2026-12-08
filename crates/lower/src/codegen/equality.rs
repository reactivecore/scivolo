// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/InterceptedMethods.scala
// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala
//! Equality and hashes of references: `eq`, `ne`, `==`, `!=`, `##` (nscplugin's
//! `genClassEquality`, `genClassUniversalEquality`, `genHashCode`).

use super::Gen;
use super::branch::Part;
use crate::Result;
use crate::backend::equality::{EqEq, boxed_hashed, eq_eq};
use names::nme;
use nir::{Bin, Comp, Op, Type, Val, ValId};
use std::cell::Cell;
use syntax::ast::Span;
use tasty::defn::PrimitiveClass;
use tasty::{Erased, SymbolId};
use typer::tpd::TNodeId;

impl<'l, 'a> Gen<'l, 'a> {
    /// `left op right` on references for `op` one of `eq`, `ne`, `==` and `!=`, the last as
    /// `!(left == right)` with `==` at the start of `left` (dotty's `InterceptedMethods`).
    pub fn gen_class_equality(
        &mut self,
        left: TNodeId,
        right: TNodeId,
        op: &str,
        span: Span,
    ) -> Result<ValId> {
        if op == nme::NE {
            let start = self.l.tpd.span(left);
            let inner = if start.exists() { Span::at(start.start()) } else { span };
            let saved = self.at_span(inner);
            let v = self.gen_class_equality(left, right, nme::EQ, inner)?;
            self.m.pos = saved;
            return Ok(self.negate(v));
        }
        let comp = if op == nme::REF_NE { Comp::Ine } else { Comp::Ieq };
        if op != nme::EQ {
            return self.gen_reference_comparison(left, right, comp);
        }

        let eq = self.l.equality()?;
        Ok(match eq_eq(self.l, left, right, false)? {
            EqEq::Boxes(_) => {
                self.gen_apply_static(eq.equals, Some(eq.boxes_runtime), &[left, right], span)?
            }
            EqEq::IsNull(_) | EqEq::SameString => self.gen_reference_comparison(left, right, comp)?,
            EqEq::Equals => {
                let l = self.gen_expr(left)?;
                let args = self.gen_args(eq.any_equals, &[right], span)?;
                self.call_method(eq.any_equals, false, l, args)
            }
            EqEq::NullSafeEquals => self.gen_null_checked_equals(left, right, eq.any_equals, span)?,
        })
    }

    /// `left eq right` or `left ne right` by `comp`.
    fn gen_reference_comparison(&mut self, left: TNodeId, right: TNodeId, comp: Comp) -> Result<ValId> {
        let object = self.class_ref(self.l.u.defn().object);
        let (l, r) = (self.gen_expr(left)?, self.gen_expr(right)?);
        Ok(self.emit(Op::Comp { comp, ty: object, l, r }))
    }

    /// `if (left eq null) right eq null else left.equals(right)`, calling `Any.equals` as
    /// `any_equals`.
    fn gen_null_checked_equals(
        &mut self,
        left: TNodeId,
        right: TNodeId,
        any_equals: SymbolId,
        span: Span,
    ) -> Result<ValId> {
        let object = self.class_ref(self.l.u.defn().object);
        let bool = self.ty(Type::Bool);
        let l = Cell::new(None);
        let l = &l;
        let parts: [Part<'_, 'l, 'a>; 3] = [
            (
                span,
                Box::new(move |g: &mut Gen<'l, 'a>| {
                    let v = g.gen_expr(left)?;
                    l.set(Some(v));
                    let null = g.val(Val::Null);
                    Ok(g.emit(Op::Comp { comp: Comp::Ieq, ty: object, l: v, r: null }))
                }),
            ),
            (
                span,
                Box::new(move |g: &mut Gen<'l, 'a>| {
                    let r = g.gen_expr(right)?;
                    let null = g.val(Val::Null);
                    Ok(g.emit(Op::Comp { comp: Comp::Ieq, ty: object, l: r, r: null }))
                }),
            ),
            (
                span,
                Box::new(move |g: &mut Gen<'l, 'a>| {
                    let args = g.gen_args(any_equals, &[right], span)?;
                    let receiver = l.get().expect("the left operand");
                    Ok(g.call_method(any_equals, false, receiver, args))
                }),
            ),
        ];
        self.gen_if_with(bool, parts)
    }

    /// `##` of `arg`: `0` for `null`, `Statics.longHash`, `doubleHash` or `floatHash` of a boxed
    /// `Long`, `Double` or `Float`, else `Statics.anyHash(arg)`.
    pub fn gen_hash_code(&mut self, arg: TNodeId, span: Span) -> Result<ValId> {
        if crate::phases::adapt::erased_type(self.l, arg) == Erased::Null {
            return Ok(self.val(Val::Int(0)));
        }
        let eq = self.l.equality()?;
        if let Some((class, unboxed)) = boxed_hashed(self.l, arg) {
            let cc = self.l.case_classes()?;
            let hash = match *class {
                PrimitiveClass::LONG => cc.long_hash,
                PrimitiveClass::DOUBLE => cc.double_hash,
                _ => cc.float_hash,
            };
            return self.gen_apply_static(hash, Some(eq.statics), &[unboxed], span);
        }
        self.gen_apply_static(eq.any_hash, Some(eq.statics), &[arg], span)
    }

    fn negate(&mut self, v: ValId) -> ValId {
        let (bool, tru) = (self.ty(Type::Bool), self.val(Val::True));
        self.emit(Op::Bin { bin: Bin::Xor, ty: bool, l: tru, r: v })
    }
}
