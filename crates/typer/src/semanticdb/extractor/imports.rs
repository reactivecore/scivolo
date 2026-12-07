// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala

use super::{Extractor, has_length};
use crate::Typer;
use crate::tpd::{List, TNodeId, Tree};
use crate::typer::constructor_proxies::needs_constructor_proxies;
use names::nme;
use rustc_hash::FxHashMap;
use tasty::{SymbolId, Type, Universe};

impl Extractor<'_> {
    /// Finds the references in the qualifier `expr` of import `t`, then records the members each
    /// of `selectors` imports at the selector (`imported_members`).
    pub fn import(&mut self, t: TNodeId, expr: TNodeId, selectors: List) {
        if !has_length(self.tpd.span(t)) {
            return;
        }
        self.traverse(expr);
        for &sel in self.tpd.items(selectors) {
            let Tree::ImportSelector { imported, .. } = *self.tpd.tree(sel) else { continue };
            let at = self.tpd.span(imported);
            for m in self.imported.get(&sel).cloned().unwrap_or_default() {
                self.use_guarded(None, m, at);
            }
        }
    }
}

/// Determines the symbols each selector of the imports in typed source file `file` refers to by
/// name, of a package also the members of its objects and its subpackage (dotty's `member` in an
/// `Import`), of a class also the inherited ones it does not override.
pub fn imported_members(typer: &mut Typer, file: TNodeId) -> FxHashMap<TNodeId, Vec<SymbolId>> {
    let mut out = FxHashMap::default();
    for t in typer.tpd.subtrees(file) {
        let Tree::Import { expr, selectors, export: false } = *typer.tpd.tree(t) else { continue };
        let site = typer.tpd.tpe(expr);
        for sel in typer.tpd.items(selectors).to_vec() {
            let Tree::ImportSelector { imported, .. } = *typer.tpd.tree(sel) else { continue };
            let Tree::Ident { name } = *typer.tpd.tree(imported) else { continue };
            let name = typer.text(name.name).to_owned();
            if name == nme::WILDCARD || name.is_empty() {
                continue;
            }
            let members = match *typer.u.ty(site) {
                Type::Package(p) => {
                    let sub = typer.u.package(&format!("{}.{name}", typer.u.full_name(p)));
                    sub.into_iter().chain(typer.package_members(p, &name)).collect()
                }
                _ => typer.type_members(site, &name),
            };
            out.insert(sel, referenced_members(typer.u, &members));
        }
    }
    out
}

/// Determines the symbols an import of `members` refers to: each term member and the companion
/// class of an object, and a class that gets a constructor proxy as that proxy's companion; the
/// owners in linearization order, the members of one owner last declared first, as dotty's scopes
/// list them.
fn referenced_members(u: &mut Universe, members: &[SymbolId]) -> Vec<SymbolId> {
    let mut members = members.to_vec();
    members.chunk_by_mut(|&a, &b| u.symbol(a).owner == u.symbol(b).owner).for_each(|run| run.reverse());
    let mut out = Vec::new();
    for &m in &members {
        if !u.symbol(m).is_term() && !u.symbol(m).is_package() {
            continue;
        }
        out.push(m);
        out.extend(u.module_class(m).and_then(|c| u.companion_class(c)));
    }
    let proxied =
        |u: &mut Universe, c: SymbolId| needs_constructor_proxies(u, c) && u.companion_module(c).is_none();
    for &m in &members {
        if proxied(u, m) {
            out.push(m);
        }
    }
    out
}
