// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Alternatives narrowed by the shapes of function arguments without parameter types (dotty's
//! `typeShape`, `normArg`, `narrowByShapes`).

use super::applicability::{ArgMatch, rigid_param_types};
use super::named::applicable_to_proto;
use super::tupled_args::TUPLED_TYPE_PARAM;
use super::{MODIFIED_FUNCTION, Member, Resolution, UNDECIDED};
use crate::typer::{Refusal, Typer};
use syntax::ast::flags;
use syntax::ast::{Ast, NodeId, Tree};
use tasty::{ANY, NOTHING, SymbolId, TypeId};

impl Resolution {
    /// Narrows `alts`, each with the type it is a member of, to those that apply to the shapes of
    /// the arguments of `proto` if one is a function without parameter types, as `x => x` has the
    /// shape `Any => Nothing`, by `arg_match`, else keeps them all (dotty's `narrowByShapes`).
    pub fn narrow_by_shapes(
        self,
        t: &mut Typer,
        alts: &[Member],
        proto: usize,
        (views, arg_match): (bool, ArgMatch),
    ) -> Result<Vec<Member>, Refusal> {
        let (args, ctx) = (t.protos[proto].args.clone(), t.protos[proto].ctx);
        if !args.iter().any(|&a| unknown_param_function(t, a).is_some()) {
            return Ok(alts.to_vec());
        }
        let mut shapes = Vec::new();
        for (i, &a) in args.iter().enumerate() {
            if let Tree::NamedArg { arg, .. } = *t.ast.tree(a) {
                shapes.push(type_shape(t, arg, false)?);
                continue;
            }
            let a = unblocked_all(t.ast, a);
            let tupled = Self::tupled_arg(t, a, i, alts)?;
            shapes.push(type_shape(t, a, tupled)?);
        }

        let mut narrowed = Vec::new();
        for &(alt, prefix) in alts {
            let fits = applicable_to_proto(t, alt, prefix, (proto, &shapes), views, arg_match, ctx);
            if fits.ok_or(UNDECIDED)? {
                narrowed.push((alt, prefix));
            }
        }
        Ok(narrowed)
    }

    /// Checks whether the shapes of the arguments of `proto` exclude all methods `alts`, as
    /// `_ + 1` excludes `def w[T](x: String)`, leaving only the `apply` members of parameterless
    /// alternatives' results (dotty's `narrowByShapes` over the alternatives `applyMembers`
    /// expands), leading implicit clauses not compared (`applied_members`). `x => x` does not
    /// exclude a member that takes a `PartialFunction`.
    pub fn shapes_exclude(self, t: &mut Typer, alts: &[SymbolId], proto: usize) -> Result<bool, Refusal> {
        let args = t.protos[proto].args.clone();
        if alts.is_empty() || !args.iter().any(|&a| unknown_param_function(t, a).is_some()) {
            return Ok(false);
        }
        let members = self.applied_members(t, alts, proto);
        let callable = (false, ArgMatch::Callable);
        Ok(!members.is_empty() && self.narrow_by_shapes(t, &members, proto, callable)?.is_empty())
    }

    /// Checks whether function argument `arg` at position `i` takes its parameters as one tuple:
    /// no alternative of `alts` takes a function of as many parameters there and one takes a
    /// function of a tuple of that many (dotty's `normArg` with `ptIsCorrectProduct`), as
    /// `(a, b) => a + b` against `((Int, Int)) => Int`.
    fn tupled_arg(t: &mut Typer, arg: NodeId, i: usize, alts: &[Member]) -> Result<bool, Refusal> {
        let Tree::Function { args, .. } = *t.ast.tree(arg) else { return Ok(false) };
        let params = t.ast.items(args).to_vec();
        if params.len() < 2 {
            return Ok(false);
        }

        let mut unary = Vec::new();
        for &(alt, prefix) in alts {
            let ps = formal_at(t, alt, i, prefix).map_or_else(Vec::new, |f| t.function_params(f));
            if ps.len() == params.len() {
                return Ok(false);
            }
            if let [p] = ps[..] {
                unary.push((alt, p));
            }
        }

        for (alt, p) in unary {
            let p = t.zonk(p);
            if t.u.sym_of(p).is_some_and(|s| t.u.symbol(s).owner == Some(alt)) {
                return Err(TUPLED_TYPE_PARAM);
            }
            if params.iter().any(|&q| !t.is_untyped_param(q)) {
                return Err(Refusal::gap("tupled function argument with parameter types"));
            }
            let p = t.fully_defined(p)?;
            let tpe = t.u.dealias(p);
            if let Some((tycon, n)) = t.u.applied(tpe).map(|(c, elems)| (c, elems.len()))
                && n == params.len()
                && t.u.is_class_named(tycon, &format!("{}{n}", crate::defn::TUPLE))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Finds the function value or case lambda that argument `arg` is if a parameter of it has no
/// type (dotty's `functionWithUnknownParamType`): `x => x + 1` or `{ case 1 => "one" }`, also
/// named or in braces.
pub fn unknown_param_function(t: &Typer, arg: NodeId) -> Option<NodeId> {
    match *t.ast.tree(arg) {
        Tree::Function { args, .. } => {
            t.ast.items(args).iter().any(|&p| t.is_untyped_param(p)).then_some(arg)
        }
        Tree::Match { selector: None, .. } => Some(arg),
        Tree::NamedArg { arg, .. } => unknown_param_function(t, arg),
        _ => unblocked(t.ast, arg).and_then(|e| unknown_param_function(t, e)),
    }
}

/// Tells whether `arg` is a block of statements before a function value or case lambda with a
/// parameter without a type, as `{ val n = 1; x => x + n }`.
pub fn is_unknown_param_block(t: &Typer, mut arg: NodeId) -> bool {
    while let Tree::Block { expr: Some(e), .. } = *t.ast.tree(arg) {
        arg = e;
    }
    unknown_param_function(t, arg).is_some()
}

/// Finds the expression of block `arg` of no statements.
fn unblocked(ast: &Ast, arg: NodeId) -> Option<NodeId> {
    match *ast.tree(arg) {
        Tree::Block { stats, expr: Some(e) } if ast.items(stats).is_empty() => Some(e),
        _ => None,
    }
}

/// Strips `arg` of enclosing blocks of no statements (dotty's `normArg` of `{ expr }`).
pub fn unblocked_all(ast: &Ast, mut arg: NodeId) -> NodeId {
    while let Some(e) = unblocked(ast, arg) {
        arg = e;
    }
    arg
}

/// Gives the shape of argument `arg` as a type, a function of several parameters taking one
/// tuple if `tupled` (dotty's `typeShape`).
fn type_shape(t: &mut Typer, arg: NodeId, tupled: bool) -> Result<TypeId, Refusal> {
    match *t.ast.tree(arg) {
        Tree::Function { args, body, .. } => {
            let contextual = closure_kind(t, arg)?;
            let n = if tupled { 1 } else { t.ast.items(args).len() };
            let mut parts = vec![ANY; n];
            parts.push(type_shape(t, body, false)?);
            Ok(t.function_of_kind(parts, contextual)?)
        }
        Tree::Match { selector: None, .. } => Ok(t.partial_function_of(ANY, NOTHING)?),
        _ => Ok(NOTHING),
    }
}

/// Tells whether function `f` is a context closure `x ?=> e` (dotty's `isContextualClosure`);
/// refuses other modifiers.
pub fn closure_kind(t: &Typer, f: NodeId) -> Result<bool, Refusal> {
    match *t.ast.tree(f) {
        Tree::Function { args, mods: None, .. } => {
            Ok(t.ast.items(args).first().is_some_and(|&p| t.is_given_param(p)))
        }
        Tree::Function { mods: Some((m, ref erased)), .. }
            if !erased.contains(&true)
                && t.ast.modifiers(m).flags.is(flags::GIVEN)
                && !t.ast.modifiers(m).flags.is(flags::IMPURE) =>
        {
            Ok(true)
        }
        _ => Err(MODIFIED_FUNCTION),
    }
}

/// Finds the parameter type of the first clause of alternative `alt` at position `i`, its type
/// parameters rigid; none for a repeated parameter (dotty's `firstParamTypes`).
pub fn formal_at(t: &mut Typer, alt: SymbolId, i: usize, prefix: Option<TypeId>) -> Option<TypeId> {
    let (formals, repeated) = rigid_param_types(t, alt, prefix)?;
    if repeated && i + 1 >= formals.len() {
        return None;
    }
    formals.get(i).copied()
}
