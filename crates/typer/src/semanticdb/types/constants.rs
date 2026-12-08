// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ConstantOps.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Constant.scala

use crate::semanticdb::proto::Message;
use tasty::tags::{
    BYTEconst, CHARconst, DOUBLEconst, FALSEconst, FLOATconst, INTconst, LONGconst, NULLconst, SHORTconst,
    TRUEconst, UNITconst,
};

/// The field numbers of the cases of a `Constant`, in the order of dotty's `Constant` tags.
mod case {
    pub const UNIT: u32 = 1;
    pub const BOOLEAN: u32 = 2;
    pub const BYTE: u32 = 3;
    pub const SHORT: u32 = 4;
    pub const CHAR: u32 = 5;
    pub const INT: u32 = 6;
    pub const LONG: u32 = 7;
    pub const FLOAT: u32 = 8;
    pub const DOUBLE: u32 = 9;
    pub const STRING: u32 = 10;
    pub const NULL: u32 = 11;
}

/// The field of the value of a constant case.
const VALUE: u32 = 1;

/// Encodes the constant of tag `tag` and bits `bits` as a `Constant` message; `None` for a tag
/// that is no literal (dotty's `toSemanticConst`).
pub fn constant(tag: u8, bits: i64) -> Option<Message> {
    let mut value = Message::default();
    let case = match tag {
        UNITconst => case::UNIT,
        FALSEconst => case::BOOLEAN,
        TRUEconst => {
            value.int(VALUE, 1);
            case::BOOLEAN
        }
        BYTEconst | SHORTconst | CHARconst | INTconst | LONGconst => {
            value.int(VALUE, bits);
            match tag {
                BYTEconst => case::BYTE,
                SHORTconst => case::SHORT,
                CHARconst => case::CHAR,
                INTconst => case::INT,
                _ => case::LONG,
            }
        }
        FLOATconst => {
            value.float(VALUE, f32::from_bits(bits as u32));
            case::FLOAT
        }
        DOUBLEconst => {
            value.double(VALUE, f64::from_bits(bits as u64));
            case::DOUBLE
        }
        NULLconst => case::NULL,
        _ => return None,
    };
    let mut out = Message::default();
    out.message(case, &value);
    Some(out)
}

/// Encodes string constant `s` as a `Constant` message.
pub fn string_constant(s: &str) -> Message {
    let mut value = Message::default();
    value.string(VALUE, s);
    let mut out = Message::default();
    out.message(case::STRING, &value);
    out
}
