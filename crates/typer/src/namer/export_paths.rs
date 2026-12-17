// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The paths of export clauses: typed ahead in their class, or in an extension an extension
//! method of the same extension (dotty's `processExports`, `exportPathSym`).

use super::exports::Exported;
use crate::ctx::{Ctx, Mode};
use crate::typer::{Pt, Typer};
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, SymbolId, TypeId};

impl Typer<'_> {
    /// Defines the forwarders of the export clauses among `body`, the statements of class `cls`
    /// indexed in `ctx`.
    pub fn process_exports(&mut self, cls: SymbolId, body: &[NodeId], mut ctx: Ctx) {
        for &stat in body {
            if let Tree::Export { expr, selectors, ext } = *self.ast.tree(stat) {
                let path_method = ext.and_then(|ext| self.export_path_method(cls, expr, ext));
                let wildcard = self.ast.items(selectors).iter().any(|&s| self.is_wildcard_selector(s));
                let path = match ext.is_some() && path_method.is_none() {
                    true => None,
                    false => self.export_path_type((expr, wildcard), path_method, ctx),
                };
                let forwarders = path.map(|p| self.export_forwarders(cls, (p, selectors), path_method, ctx));
                let forwarders = forwarders.unwrap_or_default();
                self.exports.insert(stat, Exported { path_method, forwarders });
            }
            ctx = self.after_stat(stat, ctx);
        }
    }

    /// The type of export path `expr` typed ahead in `ctx`, a stable path to a value, or a
    /// package unless a selector is a `wildcard` (dotty's `checkLegalExportPath`); the result
    /// type of `path_method` in an extension.
    fn export_path_type(
        &mut self,
        (expr, wildcard): (NodeId, bool),
        path_method: Option<SymbolId>,
        ctx: Ctx,
    ) -> Option<TypeId> {
        if let Some(m) = path_method {
            self.complete(m);
            let info = self.u.info(m);
            return Some(self.u.result_type(info));
        }
        let path = self.typed(expr, Pt::Any, ctx.with_mode(Mode::QUALIFIER));
        self.typed_ahead(expr, path, ctx);
        let at = self.ast.span(expr);
        let package = self.tpd.sym(path).filter(|&s| self.u.symbol(s).kind == Kind::Package);
        if package.is_none() && !self.is_stable_path(path) {
            self.report_unstable_prefix(path, "export prefix");
            return None;
        }
        if package.is_none() {
            self.check_realizable_path(path);
        }
        if let Some(p) = package.filter(|_| wildcard) {
            let name = &self.u.symbol(p).name;
            let text = format!(
                "Implementation restriction: package {name} is not a valid prefix for a wildcard export, as it \
                 is a package"
            );
            self.error_at(at, text);
            return None;
        }
        if !self.is_idempotent_expr(path) {
            self.error(expr, "import prefix is not a pure expression");
            return None;
        }
        Some(self.tpd.tpe(path))
    }

    /// Whether import selector `s` is `*`, `_` or `given`.
    fn is_wildcard_selector(&self, s: NodeId) -> bool {
        let Tree::ImportSelector { imported, .. } = *self.ast.tree(s) else { return false };
        matches!(*self.ast.tree(imported), Tree::Ident { name } if matches!(self.text(name.name), "" | "_"))
    }

    /// The extension method of class `cls` that path `expr` of an export in extension `ext`
    /// refers to: one of `ext` without clauses of its own; reports a path that is none.
    fn export_path_method(&mut self, cls: SymbolId, expr: NodeId, ext: NodeId) -> Option<SymbolId> {
        let found = match (self.ast.tree(expr).clone(), self.ast.tree(ext).clone()) {
            (Tree::Ident { name }, Tree::ExtMethods { paramss, methods }) => {
                let name = self.text(name.name).to_owned();
                let n = self.ast.clause_items(paramss).len();
                let own: Vec<u32> = self
                    .ast
                    .items(methods)
                    .iter()
                    .filter(|&&m| {
                        matches!(*self.ast.tree(m), Tree::DefDef { name: d, paramss, .. }
                        if self.text(d.name) == name && self.ast.clause_items(paramss).is_empty())
                    })
                    .map(|&m| self.ast.span(m).point())
                    .collect();
                let decls = self.u.decls_named(cls, &name);
                let of_ext = |t: &Self, d: &SymbolId| {
                    t.syms.flags.get(d).is_some_and(|fl| fl.is(f::EXTENSION_METHOD))
                        && t.syms.def_trees.get(d).is_some_and(|&tree| {
                            own.contains(&t.ast.span(tree).point()) && t.def_clauses(tree).len() == n
                        })
                };
                decls.into_iter().filter(|d| of_ext(self, d)).collect()
            }
            _ => Vec::new(),
        };
        match found[..] {
            [m] => Some(m),
            _ => {
                let why = match *self.ast.tree(expr) {
                    Tree::Ident { name } if found.is_empty() => {
                        format!("{} is not a parameterless companion extension method", self.text(name.name))
                    }
                    Tree::Ident { name } => format!("{} cannot be overloaded", self.text(name.name)),
                    _ => "must be a simple reference to a companion extension method".into(),
                };
                self.error_at(self.ast.span(expr), format!("export qualifier {why}"));
                None
            }
        }
    }
}
