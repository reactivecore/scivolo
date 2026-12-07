// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! Sequence literals with spreads as `VarArgsBuilder` call chains once the unit is typed (dotty's
//! `flattenSpreads`).

use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::defn::ARRAY;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::constant::Constant;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::TypeId;

/// The builders of `VarArgsBuilder` for elements of a primitive class.
const PRIMITIVE: [&str; 9] = ["Byte", "Short", "Char", "Int", "Long", "Float", "Double", "Boolean", "Unit"];
/// The name of the `VarArgsBuilder` method that adds the elements of an array.
const ADD_ARRAY: &str = "addArray";

impl Typer<'_> {
    /// Replaces each sequence literal with spreads under `root` by its `VarArgsBuilder` chain.
    pub fn flatten_spreads(&mut self, root: TNodeId) {
        let mut found = Vec::new();
        let ctxs = &self.spread_ctxs;
        self.tpd.fold((), root, &mut |(), t| {
            if let Some(&ctx) = ctxs.get(&t) {
                found.push((t, ctx));
            }
        });
        for (seq, ctx) in found {
            match self.spreads_flattened(seq, ctx) {
                Ok(chain) => {
                    let node = self.tpd.get(chain);
                    let (tree, tpe) = (node.tree.clone(), node.tpe);
                    let node = self.tpd.get_mut(seq);
                    (node.tree, node.tpe) = (tree, tpe);
                }
                Err(what) => self.unsupported_at(self.tpd.span(seq), what),
            }
        }
    }

    /// `VarArgsBuilder.ofT(n + xs.length + ...).add(x).addSeq(xs)...result()` for sequence
    /// literal `seq` with spreads, typed in `ctx`.
    fn spreads_flattened(&mut self, seq: TNodeId, ctx: Ctx) -> Result<TNodeId, Refusal> {
        let T::SeqLiteral { elems, elemtpt } = *self.tpd.tree(seq) else {
            return Err(Refusal::gap("spread"));
        };
        let elems = self.tpd.items(elems).to_vec();
        let span = self.tpd.span(seq).to_synthetic();
        let elem = self.tpd.tpe(elemtpt);
        let mut items: Vec<(TNodeId, bool)> =
            elems.iter().map(|&e| self.spread_of(e).map_or((e, false), |xs| (xs, true))).collect();
        let mut defs = Vec::new();
        if items.iter().any(|&(xs, spread)| spread && !self.is_idempotent_expr(xs)) {
            for (e, _) in &mut items {
                if !self.is_idempotent_expr(*e) {
                    *e = self.lift(&mut defs, *e, "ev", false, ctx);
                }
            }
        }
        let spreads: Vec<TNodeId> = items.iter().filter(|&&(_, spread)| spread).map(|&(xs, _)| xs).collect();
        let singles = (elems.len() - spreads.len()) as i32;
        let mut total = self.ast.node(Tree::Literal { value: Constant::Int(singles) });
        self.ast.with_span(total, span);
        for xs in spreads {
            let xs = self.spliced(xs);
            let len = self.spread_select(xs, nme::LENGTH, span);
            let plus = self.spread_select(total, nme::ADD, span);
            total = self.spread_applied(plus, &[len], span);
        }
        let class = self.u.class_symbol(elem);
        let primitive = class.map(|c| self.u.full_name(c)).and_then(|n| {
            PRIMITIVE.iter().find(|&&p| n.strip_prefix("scala.") == Some(p)).map(|p| format!("of{p}"))
        });
        let object = self.u.defn().object;
        let reference = class.is_some_and(|c| self.u.derives_from(c, object));
        let module = TName { name: self.name("scala.runtime.VarArgsBuilder"), is_type: false };
        let module = self.ast.node(Tree::TypedSplice { sym: module });
        self.ast.with_span(module, span);
        let builder = match primitive {
            Some(name) => self.spread_select(module, &name, span),
            None => {
                let fun = self.spread_select(module, if reference { "ofRef" } else { "generic" }, span);
                self.spread_type_applied(fun, elem, span)
            }
        };
        let mut chain = self.spread_applied(builder, &[total], span);
        for (e, spread) in items {
            let (method, arg) = match spread {
                true => self.spread_added(e, elem),
                false => (nme::ADD_METHOD, self.spliced(e)),
            };
            let add = self.spread_select(chain, method, span);
            chain = self.spread_applied(add, &[arg], span);
        }
        let result = self.spread_select(chain, "result", span);
        let result = self.spread_applied(result, &[], span);
        let unsupported = self.unsupported.take();
        let errors = self.diags.error_count();
        let mut typed = self.typed(result, Pt::Any, ctx);
        let refused = std::mem::replace(&mut self.unsupported, unsupported);
        if !defs.is_empty() {
            let stats = self.tpd.list(&defs);
            typed = self.build().block(stats, typed, span);
        }
        let zonked = self.zonk_trees();
        match refused.is_some() || self.diags.error_count() != errors || zonked.is_err() {
            true => Err(Refusal::gap("spread the typer cannot flatten")),
            false => Ok(typed),
        }
    }

    /// The `VarArgsBuilder` method that adds the elements of spread `xs` of elements `elem`,
    /// and `xs` cast to `Array[elem]` if it is an array of another type.
    fn spread_added(&mut self, xs: TNodeId, elem: TypeId) -> (&'static str, NodeId) {
        let tpe = self.u.widen(self.tpd.tpe(xs));
        let seq = self.resolve_full_name("scala.collection.Seq", true);
        let span = self.tpd.span(xs);
        let xs_node = self.spliced(xs);
        if self.u.class_symbol(tpe).zip(seq).is_some_and(|(c, s)| self.u.derives_from(c, s)) {
            return ("addSeq", xs_node);
        }
        let array = self.u.class_ref(ARRAY);
        let array = self.u.intern_applied(array, &[elem]);
        if self.conforms(tpe, array) {
            return (ADD_ARRAY, xs_node);
        }
        let fun = self.spread_select(xs_node, nme::AS_INSTANCE_OF, span.to_synthetic());
        (ADD_ARRAY, self.spread_type_applied(fun, array, span.to_synthetic()))
    }

    fn spread_type_applied(&mut self, fun: NodeId, targ: TypeId, span: Span) -> NodeId {
        let targ = self.type_tree(targ, span.end_pos(), true);
        let targs = [self.spliced(targ)];
        let args = self.ast.list(&targs);
        let applied = self.ast.node(Tree::TypeApply { fun, args });
        self.ast.with_span(applied, span);
        applied
    }

    fn spread_select(&mut self, qualifier: NodeId, name: &str, span: Span) -> NodeId {
        let name = TName { name: self.name(name), is_type: false };
        let select = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(select, span);
        select
    }

    fn spread_applied(&mut self, fun: NodeId, args: &[NodeId], span: Span) -> NodeId {
        let args = self.ast.list(args);
        let apply = self.ast.node(Tree::Apply { fun, args });
        self.ast.with_span(apply, span);
        apply
    }
}
