//! A class and an object of the same name in different source files of one unit.

use super::toplevel_conflicts::already_defined_message;
use crate::typer::Typer;
use syntax::ast::NodeId;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Reports dotty's `AlreadyDefined` (E161) for a package-level object whose class namesake is
    /// defined in another source file of the unit, or its JVM backend's error that the two produce
    /// classes that overwrite one another for a trait or abstract class in an earlier file.
    pub fn check_split_companions(&mut self) {
        if self.files.starts.is_empty() {
            return;
        }
        let mut defs: Vec<(SymbolId, NodeId)> = self.syms.def_trees.iter().map(|(&s, &t)| (s, t)).collect();
        defs.sort_by_key(|&(_, t)| self.ast.span(t).start());
        for (module, tree) in defs {
            let Some(owner) = self.u.symbol(module).owner else { continue };
            if !self.u.is_module(module) || self.u.symbol(owner).kind != Kind::Package {
                continue;
            }
            let name = self.u.symbol(module).name.clone();
            let decls = self.u.decls_named(owner, &name);
            let class = decls.into_iter().find(|&c| self.u.is_class(c) && !self.u.is_module_class(c));
            let Some(class) = class else { continue };
            let Some(&class_tree) = self.syms.def_trees.get(&class) else { continue };
            let (class_span, span) = (self.ast.span(class_tree), self.ast.span(tree));
            if self.file_of(class_span) == self.file_of(span) {
                continue;
            }
            if class_span.start() < span.start() && !self.has_constructor_companion(class) {
                let full = self.u.full_name(class);
                let text = format!("{full} and {full} produce classes that overwrite one another");
                self.error_at(class_span, text);
            } else {
                let text = self.already_defined(&name, false, class, None);
                self.error_at(span, already_defined_message(text));
            }
        }
    }
}
