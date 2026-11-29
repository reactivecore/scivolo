// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala
//   compiler/src/dotty/tools/backend/jvm/BCodeIdiomatic.scala
//! Conversions between primitive kinds (dotty's `genConversion`, `emitT2T`).

use super::body::{Body, Operand};
use super::{Gen, unsupported};
use classfile::{CONVERSIONS, I2B, I2C, I2S, Kind};
use lower::Result;
use names::nme;
use typer::tpd::TNodeId;

/// The names of the conversion methods of the primitive classes.
const CONVERSION_METHODS: [&str; 7] =
    [nme::TO_BYTE, nme::TO_SHORT, nme::TO_CHAR, nme::TO_INT, nme::TO_LONG, nme::TO_FLOAT, nme::TO_DOUBLE];

impl Gen<'_, '_> {
    /// Loads `receiver` converted to kind `to` by conversion method `name` without `args`;
    /// returns the slots loaded.
    pub fn conversion(
        &mut self,
        b: &mut Body,
        name: &str,
        receiver: TNodeId,
        args: &[TNodeId],
        to: Kind,
    ) -> Result<Option<i32>> {
        if !args.is_empty() || !CONVERSION_METHODS.contains(&name) {
            return unsupported(self.l.tpd.span(receiver), format!("the primitive operation {name}"));
        }
        self.expr(b, receiver)?;
        let from = Kind::of(&self.desc_of(receiver));
        convert(b, from, to);
        Ok(Some(to.slots()))
    }
}

/// Converts the value on the stack from kind `from` to `to` (dotty's `emitT2T`).
pub fn convert(b: &mut Body, from: Kind, to: Kind) {
    let (f, t) = (from.widened(), to.widened());
    if f == Kind::Reference || t == Kind::Reference {
        return;
    }
    if f != t
        && let (Some(i), Some(j)) = (f.numeric_offset(), t.numeric_offset())
    {
        b.code.insn(CONVERSIONS[usize::from(i)][usize::from(j)]);
        b.operand(b.code.stack() - t.slots(), t.slots(), Operand::Desc(t.descriptor()));
    }
    let narrow = match to {
        Kind::Byte if from != Kind::Byte => I2B,
        Kind::Char if from != Kind::Char => I2C,
        Kind::Short if !matches!(from, Kind::Short | Kind::Byte) => I2S,
        _ => return,
    };
    b.code.insn(narrow);
}

#[cfg(test)]
mod tests {
    use super::*;
    use classfile::{D2F, D2I, D2L, F2D, F2I, F2L, I2D, I2F, I2L, L2D, L2F, L2I, Pool};

    /// The bytes of converting a value of kind `from` to `to`.
    fn converted(from: Kind, to: Kind) -> Vec<u8> {
        let mut pool = Pool::default();
        let mut b = Body::new(&mut pool, None, 0);
        b.code.set_stack(from.slots());
        convert(&mut b, from, to);
        assert_eq!(b.code.stack(), to.slots(), "{from:?} to {to:?}");
        b.code.bytes
    }

    #[test]
    fn conversions_between_all_primitive_kinds() {
        use Kind::{Byte, Char, Double, Float, Int, Long, Short};
        let kinds = [Byte, Short, Char, Int, Long, Float, Double];
        let expected: [[&[u8]; 7]; 7] = [
            [&[], &[], &[I2C], &[], &[I2L], &[I2F], &[I2D]],
            [&[I2B], &[], &[I2C], &[], &[I2L], &[I2F], &[I2D]],
            [&[I2B], &[I2S], &[], &[], &[I2L], &[I2F], &[I2D]],
            [&[I2B], &[I2S], &[I2C], &[], &[I2L], &[I2F], &[I2D]],
            [&[L2I, I2B], &[L2I, I2S], &[L2I, I2C], &[L2I], &[], &[L2F], &[L2D]],
            [&[F2I, I2B], &[F2I, I2S], &[F2I, I2C], &[F2I], &[F2L], &[], &[F2D]],
            [&[D2I, I2B], &[D2I, I2S], &[D2I, I2C], &[D2I], &[D2L], &[D2F], &[]],
        ];
        for (from, row) in kinds.into_iter().zip(expected) {
            for (to, bytes) in kinds.into_iter().zip(row) {
                assert_eq!(converted(from, to), bytes, "{from:?} to {to:?}");
            }
        }
        assert!(converted(Kind::Boolean, Int).is_empty());
        assert!(converted(Kind::Reference, Int).is_empty() && converted(Int, Kind::Reference).is_empty());
    }
}
