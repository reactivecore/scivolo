// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/printers/SourceCode.scala

use super::annotated::escape;
use crate::view::{Const, constant};
use names::java_floats::{double_text, float_text};

/// Gives the text of constant type `tag`/`bits` as dotty's `SourceCode.printConstant` prints it,
/// none for a string constant.
pub fn constant_text(tag: u8, bits: i64) -> Option<String> {
    Some(match constant(tag, bits)? {
        Const::Unit => "()".into(),
        Const::Null => "null".into(),
        Const::Bool(b) => b.to_string(),
        Const::Byte(n) => n.to_string(),
        Const::Short(n) => n.to_string(),
        Const::Int(n) => n.to_string(),
        Const::Long(n) => format!("{n}L"),
        Const::Float(x) => format!("{}f", float_text(x)),
        Const::Double(x) => double_text(x),
        Const::Char(c) => {
            let mut text = String::from("'");
            escape(&mut text, c);
            text + "'"
        }
        Const::Str(_) => return None,
    })
}
