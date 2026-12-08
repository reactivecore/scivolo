// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeEval.scala
//! The `scala.compiletime.ops.float` and `double` operations on constants.

use super::folds::C;
use names::nme;

/// Folds unary operation `name` on a floating-point value; the caller narrows a `Double` result
/// to `Float` for `ops.float`.
pub fn float_unary(name: &str, a: f64) -> Option<C> {
    use C::*;
    Some(match name {
        "Abs" => Double(a.abs()),
        "Negate" => Double(-a),
        "ToInt" => Int(a as i32),
        "ToLong" => Long(a as i64),
        _ => return None,
    })
}

/// Folds binary operation `name` on floating-point values, as the JVM computes it in `Double`;
/// the caller narrows to `Float` for `ops.float`, which gives the `Float` result of the JVM.
pub fn float_op(name: &str, a: f64, b: f64) -> Option<C> {
    use C::*;
    Some(match name {
        nme::ADD => Double(a + b),
        nme::MINUS => Double(a - b),
        nme::MUL => Double(a * b),
        nme::DIV => Double(a / b),
        nme::MOD => Double(a % b),
        "Min" => Double(java_min_max(a, b, true)),
        "Max" => Double(java_min_max(a, b, false)),
        nme::LT => Bool(a < b),
        nme::GT => Bool(a > b),
        nme::LE => Bool(a <= b),
        nme::GE => Bool(a >= b),
        _ => return None,
    })
}

/// `Math.min` (or `Math.max`) of the JVM: NaN if either is NaN, `-0.0` below `0.0`.
fn java_min_max(a: f64, b: f64, min: bool) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    match (a == b, min) {
        (true, true) => f64::from_bits(a.to_bits() | b.to_bits()),
        (true, false) => f64::from_bits(a.to_bits() & b.to_bits()),
        _ if (a < b) == min => a,
        _ => b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_and_max_order_zeros_and_propagate_nan() {
        let bits = |c: Option<C>| match c {
            Some(C::Double(d)) => d.to_bits(),
            _ => panic!("not a double"),
        };
        assert_eq!(bits(float_op("Min", 0.0, -0.0)), (-0.0f64).to_bits());
        assert_eq!(bits(float_op("Max", -0.0, 0.0)), 0.0f64.to_bits());
        assert_eq!(bits(float_op("Max", -0.0, -0.0)), (-0.0f64).to_bits());
        assert!(matches!(float_op("Min", f64::NAN, 1.0), Some(C::Double(d)) if d.is_nan()));
    }
}
