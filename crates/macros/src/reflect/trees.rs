// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The trees of `quotes.reflect`: their shapes for the extractors (a tree's kind, the expression
//! numbers of its children in the extractor's order, `-1` for none, and its name), symbols,
//! printing, owners and conditionals.

use super::decode::Expr;
use super::tree_kinds::Kind;
use super::unsupported;
use super::{Answer, Fallible};
use crate::host::Host;
use crate::show_code::TreePrinter;
use crate::show_code::printed::Printed;
use std::collections::HashMap;
use tasty::{SymbolId, Type};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    pub fn tree_kind(&self, t: TNodeId) -> i32 {
        self.kind(t) as i32
    }

    pub fn show_tree(&mut self, t: TNodeId) -> Fallible<Printed> {
        self.show_code(t, TreePrinter::Code)
    }

    pub fn show_tree_short(&mut self, t: TNodeId) -> Fallible<Printed> {
        self.show_code(t, TreePrinter::ShortCode)
    }

    pub fn show_tree_ansi(&mut self, t: TNodeId) -> Fallible<Printed> {
        self.show_code(t, TreePrinter::AnsiCode)
    }

    pub fn show_structure(&mut self, t: TNodeId) -> Fallible<Printed> {
        self.show_code(t, TreePrinter::Structure)
    }

    /// `Tree.changeOwner(owner)` of `e`, as dotty sees a quote with its holes spliced in: the
    /// definitions of `e` get `owner`, and so do the copies of the trees filling the holes under
    /// it but not under its definitions, the fillings themselves left as they are for their other
    /// splices (dotty's `changeNonLocalOwners` copies them).
    pub fn change_owner(&mut self, e: Expr, owner: SymbolId) -> Expr {
        let fills: HashMap<TNodeId, TNodeId> =
            self.hole_fills().into_iter().filter_map(|(hole, fill)| Some((hole, fill?))).collect();
        let mut todo = vec![e.tree];
        while let Some(n) = todo.pop() {
            if fills.contains_key(&n) {
                self.made.reowned.insert(n, owner);
            }
            let defines = matches!(self.tpd.tree(n), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. });
            if !defines {
                todo.extend(self.tpd.children(n));
            }
        }
        self.reflect().change_owner(&[e.tree], owner);
        e
    }

    /// `If` of `trees`, its condition and its branches.
    pub fn if_(&mut self, trees: Vec<TNodeId>) -> Fallible<TNodeId> {
        let &[cond, thenp, elsep] = &trees[..] else { return unsupported("If.apply without its parts") };
        let tpe = typer::tpd::lub_of(&self.tpd, &mut self.u, &[thenp, elsep]);
        let tree = T::If { cond, thenp, elsep, inline: false };
        Ok(self.tpd.node(tree, self.expansion, Some(tpe), None))
    }

    /// `Tree.symbol` (dotty's `Tree.denot`): a definition's or reference's own symbol, else the
    /// symbol its named or `this` type denotes; a proxy tree's forwardee's; none for others.
    pub fn tree_symbol(&mut self, t: TNodeId) -> Fallible<Option<SymbolId>> {
        match *self.tpd.tree(t) {
            T::Apply { fun, .. } | T::TypeApply { fun, .. } | T::UnApply { fun, .. } => self.tree_symbol(fun),
            T::Typed { expr: inner, .. }
            | T::Super { qual: inner, .. }
            | T::AppliedTypeTree { tpt: inner, .. }
            | T::Annotated { arg: inner, .. } => self.tree_symbol(inner),
            T::Ident { .. }
            | T::Select { .. }
            | T::This { .. }
            | T::Bind { .. }
            | T::ValDef { .. }
            | T::DefDef { .. }
            | T::TypeDef { .. }
            | T::TypeTree { .. }
            | T::SingletonTypeTree { .. } => Ok(self.tpd.sym(t).or_else(|| self.denoted(t))),
            T::Literal { .. }
            | T::ClassLiteral { .. }
            | T::New { .. }
            | T::NamedArg { .. }
            | T::Closure { .. }
            | T::SeqLiteral { .. }
            | T::Assign { .. }
            | T::Block { .. }
            | T::If { .. }
            | T::CaseDef { .. }
            | T::Return { .. }
            | T::WhileDo { .. }
            | T::Try { .. }
            | T::Match { .. }
            | T::Alternative { .. }
            | T::ByNameTypeTree { .. }
            | T::TypeBoundsTree { .. }
            | T::LambdaTypeTree { .. }
            | T::Inlined { .. } => Ok(None),
            _ => unsupported("Tree.symbol of a tree the frontend does not map"),
        }
    }

    /// The symbol the named or `this` type of `t` denotes.
    fn denoted(&mut self, t: TNodeId) -> Option<SymbolId> {
        let tpe = self.tpd.get(t).tpe?;
        match *self.u.ty(tpe) {
            Type::Sym(_, s) | Type::Package(s) => Some(s),
            Type::TypeRef(..) | Type::TermRef(..) => self.u.resolve_ref(tpe),
            Type::This(c) => self.u.class_symbol(c),
            _ => None,
        }
    }

    /// The kind of `t`, its children and its name.
    pub fn shape(&mut self, t: TNodeId) -> Answer {
        let kind = self.kind(t);
        let (mut children, name) = self.parts(t, kind)?;
        if let (Kind::TypeBoundsTree, T::TypeTree { .. }) = (kind, self.tpd.tree(t)) {
            children = self.bounds_trees(t).into_iter().map(Some).collect();
        }
        let children = children.into_iter().map(|c| c.map_or(-1, |c| self.add_tree(c) as i32));
        Ok(([kind as i32].into_iter().chain(children).collect(), name.map(|n| n.encode_utf16().collect())))
    }

    /// Type trees of the bounds of type tree `t` of a bounds or alias type, at its span.
    fn bounds_trees(&mut self, t: TNodeId) -> [TNodeId; 2] {
        let span = self.tpd.span(t);
        let (lo, hi) = match *self.u.ty(self.tpd.tpe(t)) {
            Type::Bounds(lo, hi) => (lo, hi),
            Type::Alias(a) => (a, a),
            _ => (tasty::NOTHING, tasty::ANY),
        };
        [lo, hi].map(|b| self.tpd.node(T::TypeTree { inferred: false }, span, Some(b), None))
    }
}
