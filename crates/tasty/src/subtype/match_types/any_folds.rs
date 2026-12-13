// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeEval.scala
//! The `scala.compiletime.ops.any` operations, and `ops.int.ToString` (the `any` part of dotty's
//! `tryCompiletimeConstantFold`).

use super::super::Cmp;
use super::folds::{C, equal};
use crate::tags::{BYTEconst, CHARconst, FALSEconst, SHORTconst, TRUEconst};
use crate::types::{Type, TypeId};
use crate::{Kind, SymbolId};
use names::java_floats::{double_text, float_text};
use names::nme;

/// The object of `scala.compiletime.ops` with the operations on values of any type.
pub const ANY_OPS: &str = "any";
/// The operation that gives the text of a constant, also in `ops.int`.
pub const TO_STRING: &str = "ToString";
/// How many references and operations `is_const` follows, one in the other.
const MAX_CONST_DEPTH: u32 = 64;

/// A constant as `Any.==` and `Any.toString` see it.
enum Value {
    Number(C),
    Char(u16),
    Text(Box<[u16]>),
}

impl Cmp<'_> {
    /// Folds operation `name` of `scala.compiletime.ops.any` applied to `args`, `normal` once
    /// normalized: `==` and `!=` of two constants, `ToString` of one, as `ToString[1]` to `"1"`,
    /// and `IsConst` of a type known to be constant or not. `None` for an unknown argument, `null`,
    /// `()` and a class constant.
    pub fn fold_any(&mut self, name: &str, args: &[TypeId], normal: &[TypeId]) -> Option<TypeId> {
        match (name, args, normal) {
            (nme::EQ | nme::NE, _, &[a, b]) => {
                let same = match (self.value(a)?, self.value(b)?) {
                    (Value::Text(a), Value::Text(b)) => a == b,
                    (Value::Text(_), _) | (_, Value::Text(_)) => false,
                    (a, b) => equal(&a.number()?, &b.number()?),
                };
                Some(self.bool_type(same == (name == nme::EQ)))
            }
            (TO_STRING, _, &[a]) => {
                let text = self.value(a)?.text();
                Some(self.u.utf16_str_type(&text))
            }
            ("IsConst", &[arg], _) => {
                let known = self.is_const(arg, MAX_CONST_DEPTH)?;
                Some(self.bool_type(known))
            }
            _ => None,
        }
    }

    /// Reads constant type `t`.
    fn value(&self, t: TypeId) -> Option<Value> {
        if let Some(text) = self.u.str_constant(t) {
            return Some(Value::Text(text));
        }
        match *self.u.ty(t) {
            Type::Constant(CHARconst, c) => Some(Value::Char(c as u16)),
            Type::Constant(BYTEconst | SHORTconst, n) => Some(Value::Number(C::Int(n as i32))),
            Type::And(a, b) => self.value(a).or_else(|| self.value(b)),
            _ => self.const_value(t).map(Value::Number),
        }
    }

    fn bool_type(&mut self, b: bool) -> TypeId {
        self.u.intern_type(Type::Constant(if b { TRUEconst } else { FALSEconst }, 0))
    }

    /// Whether `t` is a constant type, a value of one, or an operation on constants only (dotty's
    /// `isConst`); `None` for a type parameter, local type or parameter, which may be replaced by
    /// a constant, and an open type variable.
    fn is_const(&mut self, t: TypeId, depth: u32) -> Option<bool> {
        let depth = depth.checked_sub(1)?;
        let t = self.u.dealias(t);
        if self.u.str_constant(t).is_some() {
            return Some(true);
        }
        match *self.u.ty(t) {
            Type::Constant(..) => Some(true),
            Type::Var(v) => {
                let instance = self.vars.instance(v)?;
                self.is_const(instance, depth)
            }
            Type::Param(..) => None,
            Type::Applied(tycon, args) => {
                if self.compiletime_op(tycon).is_none() {
                    return Some(false);
                }
                let args = self.u.types_of(args).to_vec();
                let known: Option<Vec<bool>> = args.into_iter().map(|a| self.is_const(a, depth)).collect();
                known.map(|k| k.into_iter().all(|c| c))
            }
            _ => {
                let Some(s) = self.named(t).and_then(|n| n.sym) else { return Some(false) };
                if !self.u.symbol(s).kind.is_term() {
                    return if self.is_local(s) { None } else { Some(false) };
                }
                if self.u.symbol(s).kind == Kind::Param {
                    return None;
                }
                match self.u.widen_once(t) {
                    Some(underlying) => self.is_const(underlying, depth),
                    None => Some(false),
                }
            }
        }
    }

    /// Whether type `s` is local to a method, its type parameter included.
    fn is_local(&self, s: SymbolId) -> bool {
        self.u.symbol(s).owner.is_some_and(|o| self.u.symbol(o).kind.is_term())
    }
}

impl Value {
    /// The number the value is compared as, a character by its code.
    fn number(self) -> Option<C> {
        match self {
            Value::Number(n) => Some(n),
            Value::Char(c) => Some(C::Int(c.into())),
            Value::Text(_) => None,
        }
    }

    /// The UTF-16 units of the value's `toString`.
    fn text(self) -> Vec<u16> {
        let text = match self {
            Value::Text(text) => return text.into_vec(),
            Value::Char(c) => return vec![c],
            Value::Number(C::Int(n)) => n.to_string(),
            Value::Number(C::Long(n)) => n.to_string(),
            Value::Number(C::Float(f)) => float_text(f),
            Value::Number(C::Double(d)) => double_text(d),
            Value::Number(C::Bool(b)) => b.to_string(),
        };
        text.encode_utf16().collect()
    }
}
