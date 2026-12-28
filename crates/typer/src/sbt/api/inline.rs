// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractAPI.scala

use super::ExtractApi;
use super::made_names::{made_within, numbered_within};
use super::text::{body, signature};
use crate::Typer;
use crate::tpd::{TNodeId, Tree};
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::tags::INLINE;
use tasty::{Kind, SymbolId};

impl ExtractApi {
    /// Renders the body of inline method `m` as text, followed by the signature and body of each
    /// inline definition it refers to, transitively, each once (dotty's `treeHash` with an
    /// `inlineOrigin`). A referred method of the classpath has its body read from its TASTy; one
    /// whose body cannot be read adds its signature only.
    pub fn inline_text(&self, typer: &mut Typer, m: SymbolId, rhs: TNodeId) -> String {
        let mut seen = FxHashSet::from_iter([m]);
        let mut todo = vec![(m, Some(rhs))];
        let mut out = String::new();
        while let Some((s, rhs)) = todo.pop() {
            if s != m {
                out.push_str(&signature(typer.u, s));
            }
            let Some(rhs) = rhs.or_else(|| self.inline_rhs(typer, s)) else { continue };
            let text = body(&typer.tpd, typer.names, typer.u, rhs);
            out.push_str(&numbered_within(&made_within(typer, rhs), &text));
            let refs: Vec<SymbolId> =
                inline_refs(typer, rhs).into_iter().filter(|&r| seen.insert(r)).collect();
            todo.extend(refs.into_iter().rev().map(|r| (r, None)));
        }
        out
    }

    /// The right-hand side of inline method `s`, of the files or read from its TASTy.
    fn inline_rhs(&self, typer: &mut Typer, s: SymbolId) -> Option<TNodeId> {
        if let Some(&rhs) = self.inline_bodies.get(&s) {
            return Some(rhs);
        }
        let mut defs = FxHashMap::default();
        typer.collect_transparent_bodies(s, false, &mut defs).ok()?;
        match *typer.tpd.tree(*defs.get(&s)?) {
            Tree::DefDef { rhs, .. } => rhs,
            _ => None,
        }
    }
}

/// The inline definitions but parameters that tree `t` and the trees under it refer to, in the
/// order of the trees.
fn inline_refs(typer: &Typer, t: TNodeId) -> Vec<SymbolId> {
    let (tpd, u) = (&typer.tpd, &*typer.u);
    let mut out = Vec::new();
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        if let (Tree::Ident { .. } | Tree::Select { .. }, Some(s)) = (tpd.tree(t), tpd.sym(t))
            && u.symbol(s).flags.has(INLINE)
            && u.symbol(s).kind != Kind::Param
            && !out.contains(&s)
        {
            out.push(s);
        }
        let start = todo.len();
        tpd.extend_children(t, &mut todo);
        todo[start..].reverse();
    }
    out
}
