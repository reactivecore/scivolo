// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The run-time tests telling the arguments of overloads apart (dotty's `RTTypeTest`,
//! `typeTestForTpe`, `topoSortDistinctsWith`).

use super::encode::BOXED_UNIT_CLASS;
use super::js_overloads::Overload;
use super::{Gen, unsupported};
use lower::Result;
use sjsir::Type;
use syntax::ast::Span;
use tasty::Erased;

/// The classes an array is an instance of besides arrays.
const ARRAY_BASES: [&str; 3] = [tasty::defn::OBJECT, "java.io.Serializable", "java.lang.Cloneable"];

/// The run-time test telling an argument of one overload from another's (dotty's `RTTypeTest`):
/// of a primitive type with its rank, of being an instance of an erased class or array type, or
/// none.
#[derive(Clone, PartialEq)]
pub enum TypeTest {
    Primitive(Type, u8),
    Instance(Erased),
    None,
}

/// The tests of an argument with the overloads each one chooses.
pub type TestGroups = Vec<(TypeTest, Vec<usize>)>;

impl Gen<'_, '_> {
    /// Determines the run-time test of an argument of erased type `e` (dotty's `typeTestForTpe`):
    /// a value class's of its class.
    pub fn type_test(&mut self, e: &Erased) -> Result<TypeTest> {
        if let Erased::Value(class, _) = e {
            return Ok(TypeTest::Instance(Erased::Class(class.clone())));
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
            _ => TypeTest::Instance(e.clone()),
        })
    }

    /// Orders `groups` so that a test comes before those it is less than (dotty's
    /// `topoSortDistinctsWith`): primitive types by rank, then classes before their base
    /// classes, no test last.
    pub fn sort_tests(&mut self, mut groups: TestGroups) -> TestGroups {
        let mut acc = Vec::new();
        while groups.len() > 1 {
            let mut max = groups.len();
            for (i, (x, _)) in groups.iter().enumerate() {
                let below = (0..groups.len()).any(|j| j != i && self.test_le(x, &groups[j].0));
                if !below {
                    max = i;
                    break;
                }
            }
            let max = max.min(groups.len() - 1);
            acc.insert(0, groups.remove(max));
        }
        if let Some(last) = groups.pop() {
            acc.insert(0, last);
        }
        acc
    }

    /// Refuses two tests of `groups` of `alts` that one argument may pass both, of a trait and a
    /// class or trait neither derives from, where an alternative of one has another Scala name
    /// than one of the other.
    pub fn check_name_order(&mut self, alts: &[Overload], groups: &TestGroups, at: Span) -> Result<()> {
        for (i, (a, sub_a)) in groups.iter().enumerate() {
            for (b, sub_b) in &groups[i + 1..] {
                let (TypeTest::Instance(Erased::Class(c1)), TypeTest::Instance(Erased::Class(c2))) = (a, b)
                else {
                    continue;
                };
                let (Some(c1), Some(c2)) =
                    (self.l.u.class_of_binary_name(c1), self.l.u.class_of_binary_name(c2))
                else {
                    continue;
                };
                let shared = self.l.u.is_trait(c1) || self.l.u.is_trait(c2);
                let unordered = !self.l.u.derives_from(c1, c2) && !self.l.u.derives_from(c2, c1);
                let name = |g: &Self, k: usize| g.l.u.symbol(alts[k].exported.sym).name.clone();
                let renamed = sub_a.iter().any(|&x| sub_b.iter().any(|&y| name(self, x) != name(self, y)));
                if shared && unordered && renamed {
                    return unsupported(
                        at,
                        "overloads of several Scala names of one JS name on unrelated traits on Scala.js",
                    );
                }
            }
        }
        Ok(())
    }

    /// Tells whether test `a` may come before test `b` (the order of dotty's
    /// `genOverloadDispatchSameArgcRec`).
    fn test_le(&mut self, a: &TypeTest, b: &TypeTest) -> bool {
        match (a, b) {
            (_, TypeTest::None) => true,
            (TypeTest::None, _) => false,
            (TypeTest::Primitive(_, r1), TypeTest::Primitive(_, r2)) => r1 <= r2,
            (TypeTest::Instance(t1), TypeTest::Instance(t2)) => self.erased_le(t1, t2),
            (TypeTest::Primitive(..), TypeTest::Instance(_)) => true,
            (TypeTest::Instance(_), TypeTest::Primitive(..)) => false,
        }
    }

    /// Tells whether erased type `a` conforms to erased type `b`, both classes or arrays.
    fn erased_le(&mut self, a: &Erased, b: &Erased) -> bool {
        match (a, b) {
            (Erased::Class(x), Erased::Class(y)) => {
                match (self.l.u.class_of_binary_name(x), self.l.u.class_of_binary_name(y)) {
                    (Some(x), Some(y)) => self.l.u.derives_from(x, y),
                    _ => x == y,
                }
            }
            (Erased::Array(x), Erased::Array(y)) => match (x.as_ref(), y.as_ref()) {
                (Erased::Prim(_), _) | (_, Erased::Prim(_)) => x == y,
                _ => self.erased_le(x, y),
            },
            (Erased::Array(_), Erased::Class(y)) => ARRAY_BASES.contains(&y.as_str()),
            _ => false,
        }
    }
}
