// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The dispatch of a JS method to the overloaded methods of its name (dotty's
//! `genExportMethodMultiAlts`, `genOverloadDispatchSameArgcRec`, `typeTestForTpe`).

use super::encode::BOXED_UNIT_CLASS;
use super::js_dispatch::{Exported, Registry};
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{MatchCase, Position, Tree, TreeKind, TreeOrJsSpread, Type, UnaryOp, Utf16String};
use syntax::ast::Span;
use tasty::Erased;

/// The JS global of the error a dispatcher throws when no overload matches.
const TYPE_ERROR: &str = "TypeError";
/// The message of that error (dotty's `genThrowTypeError`).
const NO_MATCHING_OVERLOAD: &str = "No matching overload";
/// The JS property of an array's length.
const LENGTH: &str = "length";

/// An overloaded method JS calls, where it is defined.
pub struct Overload {
    pub exported: Exported,
    pub pos: Position,
    pub at: Span,
}

/// The run-time test telling an argument of one overload from another's (dotty's `RTTypeTest`):
/// of a primitive type with its rank, or none.
#[derive(Clone, PartialEq)]
enum TypeTest {
    Primitive(Type, u8),
    None,
}

impl Gen<'_, '_> {
    /// Generates the dispatch of the JS arguments of `registry` at `pos` to the one of `alts`
    /// that takes them (dotty's `genExportMethodMultiAlts` without repeated parameters): by
    /// their count, then by the types of the arguments. Refuses overloads with default or
    /// repeated parameters and those told apart by a class type.
    pub fn gen_overloads(&mut self, alts: &[Overload], registry: &Registry, pos: &Position) -> Result<Tree> {
        for o in alts {
            let e = &o.exported;
            if e.has_repeated() || (0..e.params.len()).any(|i| e.has_default_at(i)) {
                let message =
                    "overloads with default or repeated parameters of a non-native JS class on Scala.js";
                return unsupported(o.at, message);
            }
        }
        let mut by_argc: Vec<(usize, Vec<usize>)> = Vec::new();
        for (i, o) in alts.iter().enumerate() {
            let argc = o.exported.params.len();
            match by_argc.iter_mut().find(|(n, _)| *n == argc) {
                Some((_, group)) => group.push(i),
                None => by_argc.push((argc, vec![i])),
            }
        }
        by_argc.sort_by_key(|(argc, _)| *argc);

        let mut cases = Vec::new();
        for (argc, group) in by_argc {
            let body = self.dispatch_same_argc(alts, &group, registry, (0, argc))?;
            cases.push((argc - registry.fixed.len(), body));
        }
        if let [(_, _)] = cases.as_slice() {
            return Ok(cases.pop().expect("a case").1);
        }
        let tree = |kind| Tree::new(kind, pos.clone());
        let rest = registry.rest.clone().expect("a rest parameter");
        let rest = Box::new(tree(TreeKind::VarRef { name: rest, tpe: Type::Any }));
        let length = Box::new(tree(TreeKind::StringLiteral(Utf16String::from(LENGTH))));
        let length = Box::new(tree(TreeKind::JsSelect { qualifier: rest, item: length }));
        let selector = Box::new(tree(TreeKind::AsInstanceOf { expr: length, tpe: Type::Int }));
        let cases = cases
            .into_iter()
            .map(|(k, body)| MatchCase { alts: vec![tree(TreeKind::IntLiteral(k as i32))], body })
            .collect();
        let default = Box::new(throw_type_error(pos));
        Ok(tree(TreeKind::Match { selector, cases, default, tpe: Type::Any }))
    }

    /// Dispatches to the one of `alts` at `group`, all taking `argc` arguments, by the type of
    /// argument `index` and the following (dotty's `genOverloadDispatchSameArgcRec`): the tests
    /// of primitive types by their rank, then the alternatives of no test. Refuses alternatives
    /// it cannot tell apart, which dotty reports.
    fn dispatch_same_argc(
        &mut self,
        alts: &[Overload],
        group: &[usize],
        registry: &Registry,
        (index, argc): (usize, usize),
    ) -> Result<Tree> {
        let first = &alts[group[0]];
        if let [only] = group {
            return self.gen_apply_for_exported(&alts[*only].exported, registry, &alts[*only].pos.clone());
        }
        if index >= argc {
            return unsupported(first.at, "overloads of a non-native JS class that JS cannot tell apart");
        }
        let mut by_test: Vec<(TypeTest, Vec<usize>)> = Vec::new();
        for &i in group {
            let test = self.type_test(&alts[i].exported.params[index].0, alts[i].at)?;
            match by_test.iter_mut().find(|(t, _)| *t == test) {
                Some((_, sub)) => sub.insert(0, i),
                None => by_test.push((test, vec![i])),
            }
        }
        if by_test.len() == 1 {
            return self.dispatch_same_argc(alts, group, registry, (index + 1, argc));
        }
        by_test.sort_by_key(|(t, _)| match t {
            TypeTest::Primitive(_, rank) => *rank,
            TypeTest::None => u8::MAX,
        });

        let mut elsep = throw_type_error(&first.pos);
        for (test, sub) in by_test.into_iter().rev() {
            let pos = alts[sub[0]].pos.clone();
            let arg = self.arg_ref(registry, index, &pos);
            let then = self.dispatch_same_argc(alts, &sub, registry, (index + 1, argc))?;
            elsep = match test {
                TypeTest::None => then,
                TypeTest::Primitive(test_type, _) => {
                    let cond = Box::new(Tree::new(
                        TreeKind::IsInstanceOf { expr: Box::new(arg), test_type },
                        pos.clone(),
                    ));
                    let kind =
                        TreeKind::If { cond, thenp: Box::new(then), elsep: Box::new(elsep), tpe: Type::Any };
                    Tree::new(kind, pos)
                }
            };
        }
        Ok(elsep)
    }

    /// Refers to JS argument `index` of `registry` at `pos` (dotty's `genArgRef`).
    fn arg_ref(&mut self, registry: &Registry, index: usize, pos: &Position) -> Tree {
        let tree = |kind| Tree::new(kind, pos.clone());
        match registry.fixed.get(index) {
            Some(name) => tree(TreeKind::VarRef { name: name.clone(), tpe: Type::Any }),
            None => {
                let rest = registry.rest.clone().expect("a rest parameter");
                let qualifier = Box::new(tree(TreeKind::VarRef { name: rest, tpe: Type::Any }));
                let item = Box::new(tree(TreeKind::IntLiteral((index - registry.fixed.len()) as i32)));
                tree(TreeKind::JsSelect { qualifier, item })
            }
        }
    }

    /// Determines the run-time test of an argument of erased type `e` (dotty's `typeTestForTpe`);
    /// refuses a class type at `at`.
    fn type_test(&mut self, e: &Erased, at: Span) -> Result<TypeTest> {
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

/// Throws a JS `TypeError` of no matching overload at `pos` (dotty's `genThrowTypeError`).
fn throw_type_error(pos: &Position) -> Tree {
    let tree = |kind| Tree::new(kind, pos.clone());
    let ctor = Box::new(tree(TreeKind::JsGlobalRef(Utf16String::from(TYPE_ERROR))));
    let message =
        TreeOrJsSpread::Tree(tree(TreeKind::StringLiteral(Utf16String::from(NO_MATCHING_OVERLOAD))));
    let error = Box::new(tree(TreeKind::JsNew { ctor, args: vec![message] }));
    tree(TreeKind::UnaryOp { op: UnaryOp::Throw, lhs: error })
}
