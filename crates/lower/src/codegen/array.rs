// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nir/src/main/scala/scala/scalanative/nir/Vals.scala
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala
//! Array literals: the elements, then an array allocated from them (nscplugin's
//! `genJavaSeqLiteral`).

use super::Gen;
use crate::definitions::Known;
use crate::{Result, unsupported};
use names::nme;
use nir::{Op, Type, Val, ValId};
use tasty::SymbolId;
use typer::tpd::{List, TNodeId, Tree};

impl Gen<'_, '_> {
    /// Array literal `t` with elements `elems` of type `elemtpt`: allocated from an array value if
    /// all elements are constants, not all zeroed memory's values; else allocated, then each
    /// element but those values stored.
    pub fn gen_array_literal(&mut self, t: TNodeId, elems: List, elemtpt: TNodeId) -> Result<ValId> {
        let span = self.l.tpd.span(t);
        let ty = self.gen_type(self.l.tpd.tpe(t));
        let Type::Array { elem, .. } = *self.pool.ty(ty) else {
            return unsupported(span, "a sequence literal that is not an array");
        };
        let elem = match self.l.u.erase(self.l.tpd.tpe(elemtpt)) {
            e @ (tasty::Erased::Nothing | tasty::Erased::Null) => self.erased(&e),
            _ => elem,
        };
        let elems = self.l.tpd.items(elems).to_vec();
        let mut values = Vec::new();
        for &e in &elems {
            let v = self.gen_expr(e)?;
            self.check_conforms(v, elem, self.l.tpd.span(e))?;
            values.push(v);
        }
        let saved = self.at_span(span);
        let canonical = values.iter().all(|&v| is_canonical(self.pool.val(v)));
        if canonical && values.iter().any(|&v| !self.is_default_value(v)) {
            let init = self.val(Val::ArrayValue(elem, values));
            let v = self.emit(Op::Arrayalloc { ty: elem, init, zone: None });
            self.m.pos = saved;
            return Ok(v);
        }
        let length = self.val(Val::Int(values.len() as i32));
        let arr = self.emit(Op::Arrayalloc { ty: elem, init: length, zone: None });
        for (i, (&e, &value)) in elems.iter().zip(&values).enumerate() {
            if self.is_default_value(value) {
                continue;
            }
            self.at_span(self.l.tpd.span(e));
            let idx = self.val(Val::Int(i as i32));
            self.emit(Op::Arraystore { ty: elem, arr, idx, value });
        }
        self.m.pos = saved;
        Ok(arr)
    }

    /// Call `app` of `fun` with `args` if it is `apply`, `update` or `length` of an array, or
    /// `new Array[T](n)` (nscplugin's `genArrayOp`, `newArrayMethod`); `None` for another call.
    pub fn gen_array_op(&mut self, app: TNodeId, fun: TNodeId, args: &[TNodeId]) -> Result<Option<ValId>> {
        let span = self.l.tpd.span(app);
        let Some(sym) = self.l.tpd.sym(fun) else { return Ok(None) };
        if !self.l.u.symbol(sym).owner.is_some_and(|o| self.l.is_known(o, Known::Array)) {
            return Ok(None);
        }
        let name = self.l.u.symbol(sym).name.clone();
        let array = match *self.l.tpd.tree(fun) {
            Tree::Select { qualifier, .. } => match *self.l.tpd.tree(qualifier) {
                Tree::New { .. } if name == nme::CONSTRUCTOR => {
                    let ty = self.gen_type(self.l.tpd.tpe(app));
                    let (Type::Array { elem, .. }, [length]) = (self.pool.ty(ty).clone(), args) else {
                        return unsupported(span, "arrays of generic or several dimensions");
                    };
                    let length = self.gen_expr(*length)?;
                    let saved = self.at_span(span);
                    let zone = self.zone_of(app);
                    let v = self.emit(Op::Arrayalloc { ty: elem, init: length, zone });
                    self.m.pos = saved;
                    return Ok(Some(v));
                }
                _ => qualifier,
            },
            _ => return Ok(None),
        };
        let ty = self.gen_type(self.l.tpd.tpe(array));
        let Type::Array { elem, .. } = *self.pool.ty(ty) else {
            return unsupported(span, "operations on generic arrays");
        };
        let saved = self.at_span(span);
        let arr = self.gen_expr(array)?;
        let v = match (name.as_str(), args) {
            (nme::APPLY, [i]) => {
                let idx = self.gen_expr(*i)?;
                self.emit(Op::Arrayload { ty: elem, arr, idx })
            }
            (nme::UPDATE, [i, value]) => {
                let idx = self.gen_expr(*i)?;
                let value = self.gen_expr(*value)?;
                self.emit(Op::Arraystore { ty: elem, arr, idx, value })
            }
            (nme::LENGTH, []) => self.emit(Op::Arraylength(arr)),
            _ => return unsupported(span, "array operations"),
        };
        self.m.pos = saved;
        Ok(Some(v))
    }

    /// Whether `m` is `scala.runtime.Arrays.newArray`, called statically (nscplugin's
    /// `newArrayMethod`).
    pub fn is_new_array_method(&self, m: SymbolId) -> bool {
        let owner = self.l.u.symbol(m).owner.map(|o| self.l.u.full_name(o));
        self.l.u.symbol(m).name == nme::NEW_ARRAY && owner.as_deref() == Some("scala.runtime.Arrays$")
    }

    /// Whether `v` is the value zeroed memory holds: `false`, `null`, a numeric zero but `-0.0`
    /// (NIR's `isDefaultValue`).
    fn is_default_value(&self, v: ValId) -> bool {
        match *self.pool.val(v) {
            Val::Zero(_) | Val::False | Val::Null => true,
            Val::Char(c) => c == 0,
            Val::Byte(n) => n == 0,
            Val::Short(n) => n == 0,
            Val::Int(n) => n == 0,
            Val::Long(n) => n == 0,
            Val::Size(n) => n == 0,
            Val::Float(b) => b == 0,
            Val::Double(b) => b == 0,
            _ => false,
        }
    }
}

/// Whether `v` is a constant an array value may hold (NIR's `isCanonical`).
fn is_canonical(v: &Val) -> bool {
    matches!(
        v,
        Val::True
            | Val::False
            | Val::Char(_)
            | Val::Size(_)
            | Val::Byte(_)
            | Val::Short(_)
            | Val::Int(_)
            | Val::Long(_)
            | Val::Float(_)
            | Val::Double(_)
            | Val::Global(..)
            | Val::Null
    )
}
