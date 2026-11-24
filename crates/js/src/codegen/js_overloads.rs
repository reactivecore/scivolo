// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The dispatch of a JS method to the overloaded methods of its name (dotty's
//! `genExportMethodMultiAlts`, `genOverloadDispatchSameArgcRec`).

use super::js_dispatch::{Exported, Registry};
use super::js_type_tests::{TestGroups, TypeTest};
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{MatchCase, Position, Tree, TreeKind, TreeOrJsSpread, Type, UnaryOp, Utf16String};
use syntax::ast::Span;

/// The JS global of the error a dispatcher throws when no overload matches.
const TYPE_ERROR: &str = "TypeError";
/// The message of that error (dotty's `genThrowTypeError`).
const NO_MATCHING_OVERLOAD: &str = "No matching overload";
/// The JS property of an array's length.
const LENGTH: &str = "length";

/// An overloaded method JS calls, where it is defined; for a constructor of a JS class, its
/// parameters and its number in the JS constructor.
pub struct Overload {
    pub exported: Exported,
    pub pos: Position,
    pub at: Span,
    pub ctor: Option<(Vec<tasty::SymbolId>, i32)>,
}

impl Overload {
    /// The IR type of the dispatch to `alts`: the number of a constructor, else a JS value.
    fn result_type(alts: &[Overload]) -> Type {
        match alts[0].ctor {
            Some(_) => Type::Int,
            None => Type::Any,
        }
    }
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
        Ok(tree(TreeKind::Match { selector, cases, default, tpe: Overload::result_type(alts) }))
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
            return self.gen_overload_body(&alts[*only], registry);
        }
        if index >= argc {
            return unsupported(first.at, "overloads of a non-native JS class that JS cannot tell apart");
        }
        let tpe = Overload::result_type(alts);
        let mut by_test: TestGroups = Vec::new();
        for &i in group {
            let (sym, at) = (alts[i].exported.sym, alts[i].at);
            let test = self.type_test((sym, index), &alts[i].exported.params[index].0, at)?;
            match by_test.iter_mut().find(|(t, _)| *t == test) {
                Some((_, sub)) => sub.insert(0, i),
                None => by_test.push((test, vec![i])),
            }
        }
        if by_test.len() == 1 {
            return self.dispatch_same_argc(alts, group, registry, (index + 1, argc));
        }
        let by_test = self.sort_tests(by_test);

        let mut elsep = throw_type_error(&first.pos);
        for (test, sub) in by_test.into_iter().rev() {
            let o = &alts[sub[0]];
            let (pos, at, erased) = (o.pos.clone(), o.at, o.exported.params[index].0.clone());
            let arg = self.arg_ref(registry, index, &pos);
            let then = self.dispatch_same_argc(alts, &sub, registry, (index + 1, argc))?;
            let cond = match test {
                TypeTest::None => {
                    elsep = then;
                    continue;
                }
                TypeTest::Primitive(test_type, _) => {
                    Tree::new(TreeKind::IsInstanceOf { expr: Box::new(arg), test_type }, pos.clone())
                }
                TypeTest::Instance(_) => self.is_instance_of(arg, &erased, (at, pos.clone()))?,
            };
            let (thenp, elsep_) = (Box::new(then), Box::new(elsep));
            elsep =
                Tree::new(TreeKind::If { cond: Box::new(cond), thenp, elsep: elsep_, tpe: tpe.clone() }, pos);
        }
        Ok(elsep)
    }

    /// Generates the body of overload `o` (dotty's `genBody`): a constructor's choice, else the
    /// call.
    fn gen_overload_body(&mut self, o: &Overload, registry: &Registry) -> Result<Tree> {
        match o.ctor {
            Some(_) => self.gen_ctor_dispatch_body(o, registry),
            None => self.gen_apply_for_exported(&o.exported, registry, &o.pos.clone()),
        }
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
