// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The run-time names `@targetName` gives definitions.

use crate::typer::Typer;
use crate::typer::errors::message;
use names::nme;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Tree};
use syntax::diag::ErrorMessageId::TargetNameOnTopLevelClass;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Gives `sym`, defined by `tree`, the run-time name that its `@targetName` annotation `annot`
    /// has as argument (dotty's `computeTargetName`). Reports:
    ///
    /// - an argument that is not a string literal, or empty (dotty's `checkAnnotArgs`);
    /// - a constructor, and a top-level class, trait or object (E169);
    /// - a local definition whose new name another one of its block has
    ///   (`checkNoTargetNameConflict`).
    ///
    /// The setter `y_=` of `@targetName("b") var y` keeps its name, as `PostTyper` drops the
    /// annotation from it; so does the class member a parameter makes, for the same reason. A
    /// type parameter keeps its name. An annotation without one argument gets no name; the typer
    /// reports its constructor call (E171). Refuses a type, class or object in a class.
    pub fn enter_target_name(&mut self, sym: SymbolId, tree: NodeId, annot: NodeId) {
        let refused = self.ast.span(annot);
        let Some(arg) = self.sole_arg(annot) else { return };
        let named = matches!(self.ast.tree(arg), Tree::NamedArg { .. });
        let name = match self.string_value(arg).filter(|_| !named) {
            Some(name) if name.is_empty() => {
                return self.error_at(self.ast.span(arg), "target name cannot be empty");
            }
            Some(name) => name,
            None if matches!(self.ast.tree(arg), Tree::Literal { .. }) => {
                return self.unsupported_at(refused, "@targetName of another literal than a string");
            }
            None => {
                let text = "@targetName needs a string literal as argument";
                return self.error_at(self.ast.span(arg), text);
            }
        };

        let s = self.u.symbol(sym);
        let (kind, owner) = (s.kind, s.owner);
        let flags = self.ast.mods_of(tree).map(|m| self.ast.modifiers(m).flags).unwrap_or_default();
        if kind == Kind::Param {
            return self.u.set_target(sym, &name);
        }
        if flags.is_one_of(f::PARAM.or(f::PARAM_ACCESSOR)) || flags.is(f::TYPE_PARAM) {
            return;
        }
        let owner_kind = owner.map(|o| self.u.symbol(o).kind);
        let at = self.ast.span(tree);
        if s.name == nme::CONSTRUCTOR {
            self.error_at(at, "@targetName annotation may not be used on a constructor");
        } else if owner_kind == Some(Kind::Package) {
            if self.u.is_module(sym) {
                return;
            }
            let shown = self.syms.described(self.u, sym);
            let text = format!("@targetName annotation not allowed on top-level {shown}");
            self.error_at(at.focus(), message(TargetNameOnTopLevelClass, "Syntax", true, text));
        } else if !matches!(kind, Kind::Def | Kind::Val | Kind::Param) || self.u.is_module(sym) {
            self.unsupported_at(refused, "@targetName on a type, class or object in a class");
        } else if owner_kind == Some(Kind::Class) {
            if kind == Kind::Val || !self.syms.flags_of(sym).is(f::ACCESSOR) {
                self.u.set_target(sym, &name);
            }
        } else if self.clashes_in_scope(sym, &name) {
            let text =
                format!("@targetName annotation \"{name}\" clashes with other definition in same scope");
            self.error_at(at, text);
        }
    }

    /// Whether another definition in the block of local `sym` is named `name`, or got that name
    /// before by its `@targetName`.
    fn clashes_in_scope(&mut self, sym: SymbolId, name: &str) -> bool {
        self.u.set_target(sym, name);
        let mut others = self.levels.scope_of(sym).iter().filter(|&&(_, s)| s != sym);
        others.any(|&(ref n, s)| n == name || self.u.symbol(s).target.as_deref() == Some(name))
    }

    /// The only argument of annotation `annot`.
    fn sole_arg(&self, annot: NodeId) -> Option<NodeId> {
        let Tree::Apply { args, .. } = *self.ast.tree(annot) else { return None };
        let &[arg] = self.ast.items(args) else { return None };
        Some(arg)
    }
}
