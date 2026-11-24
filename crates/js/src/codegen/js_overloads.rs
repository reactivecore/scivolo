// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The dispatch of a JS method to the overloaded methods of its name (dotty's
//! `genExportMethodMultiAlts`, `genOverloadDispatchSameArgcRec`).

use super::js_dispatch::{Exported, Registry};
use super::js_type_tests::{TestGroups, TypeTest};
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{BinaryOp, MatchCase, Position, Tree, TreeKind, TreeOrJsSpread, Type, UnaryOp, Utf16String};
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
    /// that takes them (dotty's `genExportMethodMultiAlts`): by their count, then by the types of
    /// the arguments; those with repeated parameters for the other counts.
    pub fn gen_overloads(&mut self, alts: &[Overload], registry: &Registry, pos: &Position) -> Result<Tree> {
        let max_non_repeated = alts.iter().map(|o| o.exported.max_non_repeated()).max().unwrap_or(0);
        let varargs: Vec<usize> = (0..alts.len()).filter(|&i| alts[i].exported.has_repeated()).collect();
        let mut by_argc: Vec<(usize, Vec<usize>)> = Vec::new();
        for (i, o) in alts.iter().enumerate() {
            let e = &o.exported;
            let hi = if e.has_repeated() { max_non_repeated } else { e.max_non_repeated() };
            for argc in e.min_argc()..=hi {
                match by_argc.iter_mut().find(|(n, _)| *n == argc) {
                    Some((_, group)) => group.push(i),
                    None => by_argc.push((argc, vec![i])),
                }
            }
        }
        by_argc.sort_by_key(|(argc, _)| *argc);

        let mut cases = Vec::new();
        for (argc, group) in by_argc.into_iter().filter(|(_, g)| *g != varargs) {
            let body = self.dispatch_same_argc(alts, &group, registry, (0, Some(argc)))?;
            cases.push((argc - registry.fixed.len(), body));
        }
        if cases.len() == 1 && varargs.is_empty() {
            return Ok(cases.pop().expect("a case").1);
        }
        let tree = |kind| Tree::new(kind, pos.clone());
        let rest = registry.rest.clone().expect("a rest parameter");
        let rest = Box::new(tree(TreeKind::VarRef { name: rest, tpe: Type::Any }));
        let length = Box::new(tree(TreeKind::StringLiteral(Utf16String::from(LENGTH))));
        let length = Box::new(tree(TreeKind::JsSelect { qualifier: rest, item: length }));
        let selector = Box::new(tree(TreeKind::AsInstanceOf { expr: length, tpe: Type::Int }));
        let cases: Vec<MatchCase> = cases
            .into_iter()
            .map(|(k, body)| MatchCase { alts: vec![tree(TreeKind::IntLiteral(k as i32))], body })
            .collect();
        let default = match varargs.is_empty() {
            true => throw_type_error(pos),
            false => self.dispatch_same_argc(alts, &varargs, registry, (0, None))?,
        };
        if cases.is_empty() {
            return Ok(default);
        }
        let (default, tpe) = (Box::new(default), Overload::result_type(alts));
        Ok(tree(TreeKind::Match { selector, cases, default, tpe }))
    }

    /// Dispatches to the one of `alts` at `group`, all taking the same number of arguments, by
    /// the type of argument `index` and the following up to `max_argc` (dotty's
    /// `genOverloadDispatchSameArgcRec`): the tests of primitive types by their rank, of classes
    /// before their base classes, then the alternatives of no test; an argument with a default
    /// may be `undefined`. Refuses alternatives it cannot tell apart, which dotty reports, and a
    /// test of a repeated argument.
    fn dispatch_same_argc(
        &mut self,
        alts: &[Overload],
        group: &[usize],
        registry: &Registry,
        (index, max_argc): (usize, Option<usize>),
    ) -> Result<Tree> {
        let first = &alts[group[0]];
        if let [only] = group {
            return self.gen_overload_body(&alts[*only], registry);
        }
        let exhausted = !group.iter().any(|&i| alts[i].exported.params.len() > index);
        if max_argc.is_some_and(|m| m <= index) || exhausted {
            return unsupported(first.at, "overloads of a non-native JS class that JS cannot tell apart");
        }
        let tpe = Overload::result_type(alts);
        let mut by_test: TestGroups = Vec::new();
        for &i in group {
            let (e, at) = (&alts[i].exported, alts[i].at);
            let Some((erased, false)) = e.params.get(index).cloned() else {
                return unsupported(
                    at,
                    "overloads told apart by a repeated argument of a non-native JS class",
                );
            };
            let test = self.type_test((e.sym, index), &erased, at)?;
            match by_test.iter_mut().find(|(t, _)| *t == test) {
                Some((_, sub)) => sub.insert(0, i),
                None => by_test.push((test, vec![i])),
            }
        }
        if by_test.len() == 1 {
            return self.dispatch_same_argc(alts, group, registry, (index + 1, max_argc));
        }
        self.check_name_order(alts, &by_test, first.at)?;
        let by_test = self.sort_tests(by_test);

        let mut elsep = throw_type_error(&first.pos);
        for (test, sub) in by_test.into_iter().rev() {
            let o = &alts[sub[0]];
            let (pos, at, erased) = (o.pos.clone(), o.at, o.exported.params[index].0.clone());
            let arg = self.arg_ref(registry, index, &pos);
            let then = self.dispatch_same_argc(alts, &sub, registry, (index + 1, max_argc))?;
            let test_arg = arg.clone();
            let cond = match test {
                TypeTest::None => {
                    elsep = then;
                    continue;
                }
                TypeTest::Primitive(test_type, _) => {
                    Tree::new(TreeKind::IsInstanceOf { expr: Box::new(test_arg), test_type }, pos.clone())
                }
                TypeTest::Instance(_) => self.is_instance_of(test_arg, &erased, (at, pos.clone()))?,
            };
            let cond = match sub.iter().any(|&i| alts[i].exported.has_default_at(index)) {
                true => or_undefined(cond, arg, &pos),
                false => cond,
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

/// Builds `cond || arg === undefined` at `pos`, of an argument with a default.
fn or_undefined(cond: Tree, arg: Tree, pos: &Position) -> Tree {
    let tree = |kind| Tree::new(kind, pos.clone());
    let undefined = Box::new(tree(TreeKind::Undefined));
    let is_undefined = tree(TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs: Box::new(arg), rhs: undefined });
    let yes = Box::new(tree(TreeKind::BooleanLiteral(true)));
    tree(TreeKind::If { cond: Box::new(cond), thenp: yes, elsep: Box::new(is_undefined), tpe: Type::Boolean })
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
