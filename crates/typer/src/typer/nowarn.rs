// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/core/Annotations.scala
//! `@nowarn` annotations, recorded for the reporting of warnings (dotty's `registerNowarn`).

use crate::tpd::{TNodeId, Tree as T};
use crate::typer::Typer;
use syntax::ast::constant::Constant;
use syntax::ast::{NodeId, Tree};
use syntax::diag::Nowarn;
use tasty::SymbolId;

/// The class of `@nowarn`.
pub const NOWARN_ANNOT: &str = "scala.annotation.nowarn";

/// Dotty's warning on a `@nowarn` argument that is no constant string.
const NOT_CONSTANT: &str = "filter needs to be a compile-time constant string";

impl Typer<'_> {
    /// Records annotation `annot` of definition `sym`, typed as `typed`, if it is a `@nowarn` of
    /// the definition's own tree, an object's value and class each with its own: not one copied
    /// to an export forwarder or a bean accessor.
    pub fn register_definition_nowarn(&mut self, sym: SymbolId, annot: NodeId, typed: TNodeId) {
        if !self.u.is_class_named(self.tpd.tpe(typed), NOWARN_ANNOT) {
            return;
        }
        let tree = self.syms.def_trees.get(&sym).or_else(|| self.syms.param_trees.get(&sym));
        let Some(&tree) = tree else { return };
        let (Tree::ValDef { mods, .. } | Tree::DefDef { mods, .. } | Tree::TypeDef { mods, .. }) =
            *self.ast.tree(tree)
        else {
            return;
        };
        if self.ast.items(self.ast.modifiers(mods).annotations).contains(&annot) {
            self.register_nowarn(annot, typed, tree);
        }
    }

    /// Records `@nowarn` annotation `annot`, typed as `typed`, on the definition or expression
    /// `annotated` (dotty's `Typer.registerNowarn`). Its filter is `""` for `@nowarn` and
    /// `@nowarn()`, else the argument's constant string, as `@nowarn("msg=x")` or
    /// `@nowarn(Conf.Quiet)` with `final val Quiet = "msg=x"`; another argument, as
    /// `@nowarn(x.toString)`, is warned about once and matches no warning. An annotated tree
    /// without extent, and an annotation recorded before, are left out.
    pub fn register_nowarn(&mut self, annot: NodeId, typed: TNodeId, annotated: NodeId) {
        let (at, range) = (self.ast.span(annot), self.ast.span(annotated));
        let untyped_args = match *self.ast.tree(annot) {
            Tree::Apply { args, .. } => self.ast.items(args).len(),
            _ => 0,
        };
        let typed_arg = match *self.tpd.tree(typed) {
            T::Apply { args, .. } => self.tpd.items(args).first().copied(),
            _ => None,
        };
        let (filter, filter_at) = match typed_arg.filter(|_| untyped_args > 0) {
            None => (Some(String::new()), at),
            Some(arg) => (self.constant_string(arg), self.tpd.span(arg)),
        };
        let warned =
            self.diags.items.iter().any(|d| d.start == filter_at.start() && d.message == NOT_CONSTANT);
        if filter.is_none() && !warned {
            self.warning_at(filter_at, NOT_CONSTANT);
        }

        let nowarn = Nowarn {
            annotation: (at.start(), at.end()),
            range: (range.start(), range.end()),
            filter,
            filter_at: filter_at.point(),
        };
        if range.start() < range.end() {
            self.diags.add_nowarn(nowarn);
        }
    }

    /// The constant string typed argument `arg` denotes (dotty's `argumentConstantString`).
    fn constant_string(&mut self, arg: TNodeId) -> Option<String> {
        match self.constant_of(arg)? {
            Constant::String(s) => String::from_utf16(&s).ok(),
            _ => None,
        }
    }
}
