// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The run-time tests telling the arguments of overloads apart (dotty's `RTTypeTest`,
//! `typeTestForTpe`).

use super::encode::BOXED_UNIT_CLASS;
use super::{Gen, unsupported};
use lower::Result;
use sjsir::Type;
use syntax::ast::Span;
use tasty::Erased;

/// The run-time test telling an argument of one overload from another's (dotty's `RTTypeTest`):
/// of a primitive type with its rank, or none.
#[derive(Clone, PartialEq)]
pub enum TypeTest {
    Primitive(Type, u8),
    None,
}

impl TypeTest {
    /// Orders the tests as dotty's `topoSortDistinctsWith` does: by rank, no test last.
    pub fn rank(&self) -> u8 {
        match self {
            TypeTest::Primitive(_, rank) => *rank,
            TypeTest::None => u8::MAX,
        }
    }
}

impl Gen<'_, '_> {
    /// Determines the run-time test of an argument of erased type `e` (dotty's `typeTestForTpe`);
    /// refuses a class type at `at`.
    pub fn type_test(&mut self, e: &Erased, at: Span) -> Result<TypeTest> {
        if let Erased::Value(..) = e {
            return unsupported(at, "overloads on a value class of a non-native JS class on Scala.js");
        }
        Ok(match self.ir_type(e)? {
            Type::Any | Type::AnyNotNull => TypeTest::None,
            Type::Void => TypeTest::Primitive(Type::Undef, 0),
            Type::Boolean => TypeTest::Primitive(Type::Boolean, 1),
            Type::Char => TypeTest::Primitive(Type::Char, 2),
            Type::Byte => TypeTest::Primitive(Type::Byte, 3),
            Type::Short => TypeTest::Primitive(Type::Short, 4),
            Type::Int => TypeTest::Primitive(Type::Int, 5),
            Type::Long => TypeTest::Primitive(Type::Long, 6),
            Type::Float => TypeTest::Primitive(Type::Float, 7),
            Type::Double => TypeTest::Primitive(Type::Double, 8),
            Type::Class { name, .. } if name.as_str() == BOXED_UNIT_CLASS => {
                TypeTest::Primitive(Type::Undef, 0)
            }
            Type::String => TypeTest::Primitive(Type::String, 9),
            Type::Class { name, .. } if name.as_str() == sjsir::BOXED_STRING_CLASS => {
                TypeTest::Primitive(Type::String, 9)
            }
            _ => return unsupported(at, "overloads on a class type of a non-native JS class on Scala.js"),
        })
    }
}
