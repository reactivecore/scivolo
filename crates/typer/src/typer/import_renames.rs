// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The path of an import that only renames, as `import java as j` (dotty's `typedImportQualifier`).

use super::imported_proxies::{CONSTRUCTOR_PROXY, EXPORTED_PROXY};
use super::paths::MAX_PATH_DEPTH;
use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use tasty::Type;

impl Typer<'_> {
    /// Types the path `expr` of import `tree` in `ctx`; of `import a as b`, which has none, the
    /// object, class or package that `a`, a term or else a type, is a member of. A local definition
    /// is an error.
    pub fn typed_import_qualifier(&mut self, tree: NodeId, expr: NodeId, ctx: Ctx) -> TNodeId {
        let Tree::Import { selectors, .. } = *self.ast.tree(tree) else { unreachable!() };
        if !matches!(self.ast.tree(expr), Tree::Empty) {
            return self.typed(expr, Pt::Any, ctx);
        }
        let selector = self.ast.items(selectors)[0];
        let Tree::ImportSelector { imported, .. } = *self.ast.tree(selector) else { unreachable!() };
        let Tree::Ident { name } = *self.ast.tree(imported) else { unreachable!() };

        let text = self.text(name.name).to_owned();
        let mut found = self.find_ref(&text, false, ctx);
        if matches!(found, Ok(None) | Err(CONSTRUCTOR_PROXY | EXPORTED_PROXY)) {
            found = self.find_ref(&text, true, ctx);
        }
        let prefix = match found {
            Ok(Some(found)) => found.prefix,
            Ok(None) => return self.not_found(imported, name, ctx),
            Err(what) => return self.unsupported(imported, what),
        };

        let span = self.ast.span(imported);
        let Some(prefix) = prefix.map(|p| crate::defn::package_ref(self.u, p)) else {
            let message = format!(
                "Illegal import selector: {text}\nThe selector is not a member of an object or package."
            );
            self.error(imported, message);
            return self.error_tree(span);
        };
        if let Type::Package(p) = *self.u.ty(prefix) {
            return self.build().ident(p, prefix, span);
        }
        self.path_tree_from(prefix, span, MAX_PATH_DEPTH, Some(ctx))
            .unwrap_or_else(|| self.unsupported(imported, "renaming import from this path"))
    }
}
