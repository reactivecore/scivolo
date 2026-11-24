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
use tasty::{Erased, SymbolId};

/// The run-time test telling an argument of one overload from another's (dotty's `RTTypeTest`):
/// of a primitive type with its rank, of being an instance of a class without type parameters,
/// or none.
#[derive(Clone, PartialEq)]
pub enum TypeTest {
    Primitive(Type, u8),
    Instance(SymbolId),
    None,
}

/// The tests of an argument with the overloads each one chooses.
pub type TestGroups = Vec<(TypeTest, Vec<usize>)>;

impl Gen<'_, '_> {
    /// Determines the run-time test of parameter `index` of erased type `e` of method `m`
    /// (dotty's `typeTestForTpe`); refuses a value class and a class with type parameters at `at`.
    pub fn type_test(&mut self, (m, index): (SymbolId, usize), e: &Erased, at: Span) -> Result<TypeTest> {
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
            Type::Class { .. } => match self.param_class(m, index) {
                Some(c) => TypeTest::Instance(c),
                None => {
                    return unsupported(
                        at,
                        "overloads on a generic class of a non-native JS class on Scala.js",
                    );
                }
            },
            _ => return unsupported(at, "overloads on an array of a non-native JS class on Scala.js"),
        })
    }

    /// Determines the class of parameter `index` of method `m` if it is a class without type
    /// parameters.
    fn param_class(&mut self, m: SymbolId, index: usize) -> Option<SymbolId> {
        let mut info = self.l.u.info(m);
        if let Some(p) = self.l.u.poly(info) {
            info = p.result;
        }
        let tpe = *self.l.u.method(info)?.param_types().get(index)?;
        let tpe = self.l.u.dealias(tpe);
        let c = self.l.u.class_symbol(tpe)?;
        self.l.u.type_params(c).is_empty().then_some(c)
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
                let (TypeTest::Instance(c1), TypeTest::Instance(c2)) = (a, b) else { continue };
                let shared = self.l.u.is_trait(*c1) || self.l.u.is_trait(*c2);
                let unordered = !self.l.u.derives_from(*c1, *c2) && !self.l.u.derives_from(*c2, *c1);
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
            (TypeTest::Instance(c1), TypeTest::Instance(c2)) => self.l.u.derives_from(*c1, *c2),
            (TypeTest::Primitive(..), TypeTest::Instance(_)) => true,
            (TypeTest::Instance(_), TypeTest::Primitive(..)) => false,
        }
    }
}
