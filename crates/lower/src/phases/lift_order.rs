// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! The order of the methods `LambdaLift` appends to a class: that of the traversal of the unit
//! that lifts them, a nested or local class's at its place among the statements of its class,
//! the constructor's statements (field initializers and class statements) before the methods.

use super::local_free::{enclosing_class, original_owner};
use crate::Lower;
use crate::symbols::has;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::Kind;
use tasty::tags::{FIELDaccessor, LAZY};
use typer::tpd::{TNodeId, Tree};

/// The rank of the statements of a class's constructor among its statements: first, as dotty
/// lifts out of the constructor, where `Constructors` moved them, before the methods.
const CONSTRUCTOR_RANK: usize = 0;
/// The rank of the methods and nested classes among a class's statements.
const MEMBER_RANK: usize = 1;

/// The statements of class definition `td` whose functions are lifted, in order: the arguments
/// of its trait parents, then its body.
pub fn class_stats(l: &mut Lower, td: TNodeId) -> Vec<TNodeId> {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { return Vec::new() };
    let Tree::Template { parents, body, .. } = *l.tpd.tree(template) else { return Vec::new() };
    let mut stats = super::trait_params::trait_args(l, parents);
    stats.extend_from_slice(l.tpd.items(body));
    stats
}

/// Tells whether class statement `stat` runs in the constructor: a field initializer, a trait
/// argument or a class statement, not a method (a lazy val's included) or a class.
pub fn in_constructor(l: &Lower, stat: TNodeId) -> bool {
    match (l.tpd.tree(stat), l.tpd.sym(stat)) {
        (Tree::DefDef { .. }, Some(s)) => has(l.u, s, FIELDaccessor) && !has(l.u, s, LAZY),
        (Tree::TypeDef { .. }, _) => false,
        _ => true,
    }
}

/// Determines the sort key of statement `index` of a class, in its constructor or not, at place
/// `seq` of its traversal (`function_seq`, `class_seq`); `class_path` fills in the last element
/// with a class's source position.
pub fn stat_key(in_ctor: bool, index: usize, seq: usize) -> [usize; 4] {
    [if in_ctor { CONSTRUCTOR_RANK } else { MEMBER_RANK }, index, seq, 0]
}

/// Determines the place in its class's traversal of the function lifted `rank`-th (post-order).
pub fn function_seq(rank: usize) -> usize {
    2 * rank + 1
}

/// Determines the place in its class's traversal of a local class at `span` in statement `stat`,
/// among `functions` (each one's statement and definition span): after those of earlier
/// statements and those ending before it, before those it is in.
fn class_seq(stat: usize, span: Span, functions: &[(usize, Span)]) -> usize {
    let before = |&&(s, f): &&(usize, Span)| s < stat || s == stat && f.exists() && f.end() <= span.start();
    2 * functions.iter().filter(before).count()
}

/// Determines the keys (`stat_key`) of the statements holding class definition `td`, from the
/// outermost class among `classes` down: of a nested class its definition, of a local class the
/// statement it was defined in at its place among the functions of the class (spans of their
/// definitions in `functions`) and source position; `usize::MAX` for a class in no statement of
/// a class.
pub fn class_path(
    l: &mut Lower,
    mut td: TNodeId,
    classes: &[TNodeId],
    functions: &FxHashMap<TNodeId, Vec<(usize, Span)>>,
) -> Vec<usize> {
    let mut path = Vec::new();
    while let Some(owner) = l.tpd.sym(td).and_then(|c| original_owner(l, c))
        && l.u.symbol(owner).kind != Kind::Package
    {
        let class = enclosing_class(l, owner);
        let Some(&outer) = classes.iter().find(|&&t| l.tpd.sym(t) == Some(class)) else {
            path.push([usize::MAX; 4]);
            break;
        };

        let stats = class_stats(l, outer);
        let span = l.tpd.span(td);
        let index = if owner == class {
            stats.iter().position(|&s| s == td)
        } else {
            span.exists().then(|| stats.iter().position(|&s| l.tpd.span(s).contains(span))).flatten()
        };
        path.push(index.map_or([usize::MAX; 4], |i| {
            let seq = match functions.get(&outer) {
                Some(fs) if owner != class => class_seq(i, span, fs),
                _ => 0,
            };
            let [rank, index, seq, _] = stat_key(in_constructor(l, stats[i]), i, seq);
            [rank, index, seq, if span.exists() { span.start() as usize } else { 0 }]
        }));
        td = outer;
    }
    path.reverse();
    path.concat()
}

/// Appends each lifted method of `placed` to its class definition, ordered by the path of the
/// statement it comes from (`class_path` and the statement's `stat_key`), stably.
pub fn append_in_order(l: &mut Lower, mut placed: Vec<(TNodeId, Vec<usize>, TNodeId)>) {
    placed.sort_by(|a, b| a.1.cmp(&b.1));
    for (td, _, def) in placed {
        super::outer_traits::append(l, td, &[def]);
    }
}
