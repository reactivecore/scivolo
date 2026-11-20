// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Trees.scala

use crate::Error;
use crate::names::{self, CLASS_CLASS, THROWABLE_CLASS};
use crate::ty::Type;

/// Defines an operator enum whose codes count from 1 in declaration order, with its decoder.
macro_rules! op_codes {
    ($(#[$doc:meta])* $name:ident { $($variant:ident),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum $name { $($variant),* }

        impl $name {
            const ALL: &[$name] = &[$($name::$variant),*];

            /// Returns the serialized code.
            pub fn code(self) -> i32 {
                self as i32 + 1
            }

            /// Returns the operator of a serialized code.
            pub fn from_code(code: i32) -> Result<Self, Error> {
                usize::try_from(code - 1)
                    .ok()
                    .and_then(|i| Self::ALL.get(i).copied())
                    .ok_or_else(|| Error::invalid(format!("unknown {} {code}", stringify!($name))))
            }
        }
    };
}

op_codes!(
    /// A unary operation on Scala values.
    UnaryOp {
        BooleanNot, CharToInt, ByteToInt, ShortToInt, IntToLong, IntToDouble, FloatToDouble,
        IntToChar, IntToByte, IntToShort, LongToInt, DoubleToInt, DoubleToFloat, LongToDouble,
        DoubleToLong, LongToFloat, StringLength, CheckNotNull, ClassName, ClassIsPrimitive,
        ClassIsInterface, ClassIsArray, ClassComponentType, ClassSuperClass, ArrayLength,
        GetClass, Clone, IdentityHashCode, WrapAsThrowable, UnwrapFromThrowable, Throw,
        FloatToBits, FloatFromBits, DoubleToBits, DoubleFromBits, IntClz, LongClz,
        UnsignedIntToLong, BoolToInt,
    }
);

op_codes!(
    /// A binary operation on Scala values.
    BinaryOp {
        RefEq, RefNe, StringConcat, BooleanEq, BooleanNe, BooleanOr, BooleanAnd,
        IntAdd, IntSub, IntMul, IntDiv, IntRem, IntOr, IntAnd, IntXor, IntShl, IntLShr, IntAShr,
        IntEq, IntNe, IntLt, IntLe, IntGt, IntGe,
        LongAdd, LongSub, LongMul, LongDiv, LongRem, LongOr, LongAnd, LongXor, LongShl, LongLShr,
        LongAShr, LongEq, LongNe, LongLt, LongLe, LongGt, LongGe,
        FloatAdd, FloatSub, FloatMul, FloatDiv, FloatRem,
        DoubleAdd, DoubleSub, DoubleMul, DoubleDiv, DoubleRem,
        DoubleEq, DoubleNe, DoubleLt, DoubleLe, DoubleGt, DoubleGe,
        StringCharAt, ClassIsInstance, ClassIsAssignableFrom, ClassCast, ClassNewArray,
        IntUnsignedDiv, IntUnsignedRem, LongUnsignedDiv, LongUnsignedRem,
        IntUnsignedLt, IntUnsignedLe, IntUnsignedGt, IntUnsignedGe,
        LongUnsignedLt, LongUnsignedLe, LongUnsignedGt, LongUnsignedGe,
    }
);

op_codes!(
    /// A JavaScript unary operator: `+ - ~ ! typeof`.
    JsUnaryOp { Plus, Minus, BitNot, Not, Typeof }
);

op_codes!(
    /// A JavaScript binary operator.
    JsBinaryOp {
        StrictEq, StrictNe, Add, Sub, Mul, Div, Rem, BitOr, BitAnd, BitXor, Shl, AShr, LShr,
        Lt, Le, Gt, Ge, And, Or, In, Instanceof, Exp,
    }
);

fn class_type(name: &str, nullable: bool, exact: bool) -> Type {
    let name = names::ClassName::new(name).expect("well-known class name");
    Type::Class { name, nullable, exact }
}

impl UnaryOp {
    /// Returns the result type of the operation on an argument of type `arg`.
    pub fn result_type(self, arg: &Type) -> Type {
        use UnaryOp::*;
        match self {
            BooleanNot | ClassIsPrimitive | ClassIsInterface | ClassIsArray => Type::Boolean,
            IntToChar => Type::Char,
            IntToByte => Type::Byte,
            IntToShort => Type::Short,
            CharToInt | ByteToInt | ShortToInt | LongToInt | DoubleToInt | StringLength | ArrayLength
            | IdentityHashCode | FloatToBits | IntClz | LongClz | BoolToInt => Type::Int,
            IntToLong | DoubleToLong | DoubleToBits | UnsignedIntToLong => Type::Long,
            DoubleToFloat | LongToFloat | FloatFromBits => Type::Float,
            IntToDouble | LongToDouble | FloatToDouble | DoubleFromBits => Type::Double,
            CheckNotNull | Clone => arg.to_non_nullable(),
            ClassName => Type::String,
            ClassComponentType | ClassSuperClass | GetClass => class_type(CLASS_CLASS, true, true),
            WrapAsThrowable => class_type(THROWABLE_CLASS, false, false),
            UnwrapFromThrowable => Type::Any,
            Throw => Type::Nothing,
        }
    }
}

impl BinaryOp {
    /// Returns the result type of the operation.
    pub fn result_type(self) -> Type {
        use BinaryOp::*;
        match self {
            StringConcat => Type::String,
            IntAdd | IntSub | IntMul | IntDiv | IntRem | IntOr | IntAnd | IntXor | IntShl | IntLShr
            | IntAShr | IntUnsignedDiv | IntUnsignedRem => Type::Int,
            LongAdd | LongSub | LongMul | LongDiv | LongRem | LongOr | LongAnd | LongXor | LongShl
            | LongLShr | LongAShr | LongUnsignedDiv | LongUnsignedRem => Type::Long,
            FloatAdd | FloatSub | FloatMul | FloatDiv | FloatRem => Type::Float,
            DoubleAdd | DoubleSub | DoubleMul | DoubleDiv | DoubleRem => Type::Double,
            StringCharAt => Type::Char,
            ClassCast => Type::Any,
            ClassNewArray => Type::AnyNotNull,
            _ => Type::Boolean,
        }
    }
}

impl JsBinaryOp {
    /// Returns the result type: `boolean` for `===` and `!==`, `any` otherwise.
    pub fn result_type(self) -> Type {
        match self {
            JsBinaryOp::StrictEq | JsBinaryOp::StrictNe => Type::Boolean,
            _ => Type::Any,
        }
    }
}
