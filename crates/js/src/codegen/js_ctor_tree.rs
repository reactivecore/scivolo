// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The statements of the secondary constructors of a non-native JS class in its one JS
//! constructor, each run if the chosen constructor calls it (dotty's `ConstructorTree`,
//! `genJSClassCtorBody`).

use super::js_ctor_parts::SecondaryCtor;
use super::js_dispatch::Exported;
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{BinaryOp, LocalName, Position, Tree, TreeKind, Type};
use tasty::SymbolId;

/// A constructor in the tree of the constructors calling one another, the primary one at its
/// root (dotty's `ConstructorTree`): the index of a secondary one, its number, the highest
/// number of it and of those calling it, and those, numbered in preorder.
pub struct CtorNode {
    pub ctor: Option<usize>,
    pub num: i32,
    hi: i32,
    pub children: Vec<CtorNode>,
}

impl CtorNode {
    /// Builds the tree of primary constructor `primary` and `secondaries`.
    pub fn of(primary: SymbolId, secondaries: &[SecondaryCtor]) -> CtorNode {
        let mut next = 0;
        node(None, primary, secondaries, &mut next)
    }

    /// Lists the constructors of the tree in preorder, each with its number.
    pub fn preorder(&self, out: &mut Vec<(Option<usize>, i32)>) {
        out.push((self.ctor, self.num));
        for c in &self.children {
            c.preorder(out);
        }
    }
}

fn node(ctor: Option<usize>, sym: SymbolId, secondaries: &[SecondaryCtor], next: &mut i32) -> CtorNode {
    let num = *next;
    *next += 1;
    let mut children = Vec::new();
    for (i, s) in secondaries.iter().enumerate() {
        if s.target == sym {
            children.push(node(Some(i), s.sym, secondaries, next));
        }
    }
    let hi = children.last().map_or(num, |c| c.hi);
    CtorNode { ctor, num, hi, children }
}

/// The local of the number of the chosen constructor, and where the JS constructor is.
pub struct Chosen<'c> {
    pub overload: &'c LocalName,
    pub pos: &'c Position,
}

impl Gen<'_, '_> {
    /// Generates the statements of secondary constructor `node` and of those calling it before
    /// they call `node`'s target, of parameters `target_params` (dotty's `preStats`): theirs before
    /// the call, then the arguments of the call assigned to the parameters.
    pub fn ctor_pre_stats(
        &mut self,
        node: &CtorNode,
        (target_params, secondaries): (&[SymbolId], &[SecondaryCtor]),
        chosen: &Chosen,
    ) -> Result<Tree> {
        let ctor = &secondaries[node.ctor.expect("a secondary constructor")];
        let mut stats = Vec::new();
        for c in &node.children {
            stats.push(self.ctor_pre_stats(c, (&ctor.params, secondaries), chosen)?);
        }
        stats.extend(ctor.before.iter().cloned());
        let mut normal = Vec::new();
        for (&param, arg) in target_params.iter().zip(&ctor.args) {
            let rhs = match arg {
                Some(arg) => arg.clone(),
                None => self.default_ctor_arg((ctor, target_params), normal.len(), (&normal, chosen.pos))?,
            };
            let lhs = self.var_ref(param, chosen.pos.clone())?;
            if !self.is_capture_param(param) {
                normal.push(lhs.clone());
            }
            stats.push(Tree::new(
                TreeKind::Assign { lhs: Box::new(lhs), rhs: Box::new(rhs) },
                chosen.pos.clone(),
            ));
        }
        Ok(if_overload(node, Tree::block(stats, chosen.pos.clone()), chosen))
    }

    /// Calls the default getter of argument `index`, but the class captures, of the constructor
    /// `ctor` calls, of parameters `params`, of the previous arguments `prev`, an outer instance
    /// at `outer_at` (dotty's `genCallDefaultGetter` of `preStats`).
    fn default_ctor_arg(
        &mut self,
        (ctor, params): (&SecondaryCtor, &[SymbolId]),
        index: usize,
        (prev, outer_at): (&[Tree], &Position),
    ) -> Result<Tree> {
        let captured: Vec<bool> = params.iter().map(|&p| self.is_capture_param(p)).collect();
        let exported = Exported::of_kept(self, ctor.target, &captured)?;
        let Some(getter) = exported.default_getter(index) else {
            return unsupported(syntax::ast::Span::NONE, "a default argument without getter on Scala.js");
        };
        self.call_default_getter(&exported, getter, prev, (&ctor.pos, outer_at))
    }

    /// Generates the statements of secondary constructor `node` and of those calling it after
    /// they call `node`'s target (dotty's `postStats`).
    pub fn ctor_post_stats(
        &mut self,
        node: &CtorNode,
        secondaries: &[SecondaryCtor],
        chosen: &Chosen,
    ) -> Tree {
        let ctor = &secondaries[node.ctor.expect("a secondary constructor")];
        let mut stats: Vec<Tree> = ctor.after.clone();
        for c in &node.children {
            stats.push(self.ctor_post_stats(c, secondaries, chosen));
        }
        if_overload(node, Tree::block(stats, chosen.pos.clone()), chosen)
    }
}

/// Runs `body` if the chosen constructor is `node` or one calling it (dotty's `ifOverload`).
fn if_overload(node: &CtorNode, body: Tree, chosen: &Chosen) -> Tree {
    if let TreeKind::Skip = body.kind {
        return body;
    }
    let tree = |kind| Tree::new(kind, chosen.pos.clone());
    let x = || Box::new(tree(TreeKind::VarRef { name: chosen.overload.clone(), tpe: Type::Int }));
    let int = |n| Box::new(tree(TreeKind::IntLiteral(n)));
    let cond = match node.num == node.hi {
        true => tree(TreeKind::BinaryOp { op: BinaryOp::IntEq, lhs: int(node.num), rhs: x() }),
        false => {
            let lhs = tree(TreeKind::BinaryOp { op: BinaryOp::IntLe, lhs: int(node.num), rhs: x() });
            let rhs = tree(TreeKind::BinaryOp { op: BinaryOp::IntLe, lhs: x(), rhs: int(node.hi) });
            let no = Box::new(tree(TreeKind::BooleanLiteral(false)));
            tree(TreeKind::If { cond: Box::new(lhs), thenp: Box::new(rhs), elsep: no, tpe: Type::Boolean })
        }
    };
    let skip = Box::new(tree(TreeKind::Skip));
    tree(TreeKind::If { cond: Box::new(cond), thenp: Box::new(body), elsep: skip, tpe: Type::Void })
}
