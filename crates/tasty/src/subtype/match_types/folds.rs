// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeEval.scala
//! The `scala.compiletime.ops` operations on constants of `int`, `long`, `float`, `double`,
//! `boolean` and `any` (dotty's `tryCompiletimeConstantFold`), the floating-point ones through
//! `float_folds.rs`.

use super::float_folds::{float_op, float_unary};
use crate::tags::{DOUBLEconst, FALSEconst, FLOATconst, INTconst, LONGconst, TRUEconst};
use crate::types::Type;
use names::nme;

/// A constant an operation takes or gives.
#[derive(Clone, Copy, PartialEq)]
pub enum C {
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Bool(bool),
}

impl C {
    /// Reads the constant of constant type `tag` with payload `bits`.
    pub fn of(tag: u8, bits: i64) -> Option<C> {
        Some(match tag {
            INTconst => C::Int(bits as i32),
            LONGconst => C::Long(bits),
            FLOATconst => C::Float(f32::from_bits(bits as u32)),
            DOUBLEconst => C::Double(f64::from_bits(bits as u64)),
            TRUEconst => C::Bool(true),
            FALSEconst => C::Bool(false),
            _ => return None,
        })
    }

    /// Makes the constant type of the constant.
    pub fn to_type(self) -> Type {
        match self {
            C::Int(n) => Type::Constant(INTconst, n as i64),
            C::Long(n) => Type::Constant(LONGconst, n),
            C::Float(f) => Type::Constant(FLOATconst, f.to_bits() as i64),
            C::Double(d) => Type::Constant(DOUBLEconst, d.to_bits() as i64),
            C::Bool(true) => Type::Constant(TRUEconst, 0),
            C::Bool(false) => Type::Constant(FALSEconst, 0),
        }
    }
}

/// Folds operation `name` of object `module` of `scala.compiletime.ops` applied to `args`.
pub fn fold(module: &str, name: &str, args: &[C]) -> Option<C> {
    use C::*;
    Some(match (module, name, args) {
        ("any", nme::EQ, [a, b]) => Bool(equal(a, b)),
        ("any", nme::NE, [a, b]) => Bool(!equal(a, b)),
        ("int", "S", [Int(n)]) if *n >= 0 && *n < i32::MAX => Int(n + 1),
        ("int", "Abs", [Int(n)]) => Int(n.wrapping_abs()),
        ("int", "Negate", [Int(n)]) => Int(n.wrapping_neg()),
        ("int", "ToLong", [Int(n)]) => Long(*n as i64),
        ("int", "ToFloat", [Int(n)]) => Float(*n as f32),
        ("int", "ToDouble", [Int(n)]) => Double(*n as f64),
        ("long", "Abs", [Long(n)]) => Long(n.wrapping_abs()),
        ("long", "Negate", [Long(n)]) => Long(n.wrapping_neg()),
        ("long", "ToInt", [Long(n)]) => Int(*n as i32),
        ("long", "ToFloat", [Long(n)]) => Float(*n as f32),
        ("long", "ToDouble", [Long(n)]) => Double(*n as f64),
        ("int", "NumberOfLeadingZeros", [Int(n)]) => Int(n.leading_zeros() as i32),
        ("long", "NumberOfLeadingZeros", [Long(n)]) => Int(n.leading_zeros() as i32),
        ("int", _, [Int(a), Int(b)]) => match int_op(name, *a as i64, *b as i64, i32::BITS)? {
            Long(n) => Int(n as i32),
            c => c,
        },
        ("long", _, [Long(a), Long(b)]) => int_op(name, *a, *b, i64::BITS)?,
        ("float", "ToDouble", [Float(a)]) => Double(*a as f64),
        ("float", _, [Float(a)]) => match float_unary(name, *a as f64)? {
            Double(d) => Float(d as f32),
            c => c,
        },
        ("float", _, [Float(a), Float(b)]) => match float_op(name, *a as f64, *b as f64)? {
            Double(d) => Float(d as f32),
            c => c,
        },
        ("double", "ToFloat", [Double(a)]) => Float(*a as f32),
        ("double", _, [Double(a)]) => float_unary(name, *a)?,
        ("double", _, [Double(a), Double(b)]) => float_op(name, *a, *b)?,
        ("boolean", nme::NOT, [Bool(a)]) => Bool(!a),
        ("boolean", nme::ZAND, [Bool(a), Bool(b)]) => Bool(*a && *b),
        ("boolean", nme::ZOR, [Bool(a), Bool(b)]) => Bool(*a || *b),
        ("boolean", nme::XOR, [Bool(a), Bool(b)]) => Bool(a ^ b),
        _ => return None,
    })
}

/// Gives the message of the `ArithmeticException` that operation `name` of object `module` of
/// `scala.compiletime.ops` throws on `args`: `int` or `long` `/` or `%` by zero.
pub fn failure(module: &str, name: &str, args: &[C]) -> Option<&'static str> {
    let by_zero =
        matches!((module, args), ("int", [C::Int(_), C::Int(0)]) | ("long", [C::Long(_), C::Long(0)]));
    (by_zero && (name == nme::DIV || name == nme::MOD)).then_some("/ by zero")
}

/// `a == b` as Scala compares boxed values (`BoxesRunTime.equals`): the same constant, also a
/// NaN, equal to itself, numbers by value in the wider of their types.
fn equal(a: &C, b: &C) -> bool {
    use C::*;
    match (*a, *b) {
        (Float(x), Float(y)) if x.to_bits() == y.to_bits() => true,
        (Double(x), Double(y)) if x.to_bits() == y.to_bits() => true,
        (Bool(x), Bool(y)) => x == y,
        (Bool(_), _) | (_, Bool(_)) => false,
        (Double(_), _) | (_, Double(_)) => as_f64(a) == as_f64(b),
        (Float(_), _) | (_, Float(_)) => as_f32(a) == as_f32(b),
        _ => as_i64(a) == as_i64(b),
    }
}

/// The value of an integer constant as a `Long`.
fn as_i64(c: &C) -> i64 {
    match *c {
        C::Int(n) => n as i64,
        C::Long(n) => n,
        _ => 0,
    }
}

/// The value of a numeric constant as a `Double`, a `Long` rounded as `Long.toDouble`.
fn as_f64(c: &C) -> f64 {
    match *c {
        C::Float(f) => f as f64,
        C::Double(d) => d,
        C::Int(n) => n as f64,
        C::Long(n) => n as f64,
        C::Bool(_) => f64::NAN,
    }
}

/// The value of a `Float` or integer constant as a `Float`.
fn as_f32(c: &C) -> f32 {
    match *c {
        C::Float(f) => f,
        C::Int(n) => n as f32,
        C::Long(n) => n as f32,
        _ => f32::NAN,
    }
}

/// Binary operation `name` on integers of `width` bits, wrapping and masking shift distances as
/// the JVM does for the width the caller narrows to.
fn int_op(name: &str, a: i64, b: i64, width: u32) -> Option<C> {
    use C::*;
    let shift = (b as u32) & (width - 1);
    let unsigned = if width == i32::BITS { a as u32 as u64 } else { a as u64 };
    Some(match name {
        nme::XOR => Long(a ^ b),
        "BitwiseAnd" => Long(a & b),
        "BitwiseOr" => Long(a | b),
        nme::ASR => Long(a >> shift),
        nme::LSL => Long(a << shift),
        nme::LSR => Long((unsigned >> shift) as i64),
        nme::ADD => Long(a.wrapping_add(b)),
        nme::MINUS => Long(a.wrapping_sub(b)),
        nme::MUL => Long(a.wrapping_mul(b)),
        nme::DIV if b != 0 => Long(a.wrapping_div(b)),
        nme::MOD if b != 0 => Long(a.wrapping_rem(b)),
        "Min" => Long(a.min(b)),
        "Max" => Long(a.max(b)),
        nme::LT => Bool(a < b),
        nme::GT => Bool(a > b),
        nme::LE => Bool(a <= b),
        nme::GE => Bool(a >= b),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nan_constant_equals_itself_only() {
        let eq = |a, b| fold("any", nme::EQ, &[a, b]) == Some(C::Bool(true));
        assert!(eq(C::Double(f64::NAN), C::Double(f64::NAN)));
        assert!(eq(C::Float(f32::NAN), C::Float(f32::NAN)));
        assert!(!eq(C::Float(f32::NAN), C::Double(f64::NAN)));
        assert!(eq(C::Double(0.0), C::Double(-0.0)));
        assert!(fold("any", nme::NE, &[C::Double(f64::NAN), C::Double(f64::NAN)]) == Some(C::Bool(false)));
    }
}
