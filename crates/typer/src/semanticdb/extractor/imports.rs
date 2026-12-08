// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala

use super::{Extractor, has_length};
use crate::Typer;
use crate::semanticdb::occurrences::REFERENCE;
use crate::tpd::{List, TNodeId, Tree};
use crate::typer::constructor_proxies::needs_constructor_proxies;
use names::nme;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::{ClassOrigin, Kind, SymbolId, Type, Universe};

/// A symbol an import selector refers to.
#[derive(Clone, Copy)]
pub enum Imported {
    /// A member of the qualifier.
    Member(SymbolId),
    /// The object of a top-level class from TASTy on the class path that has none, which dotty's
    /// class path loader enters with the class and marks absent.
    AbsentModule(SymbolId),
}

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
                match m {
                    Imported::Member(m) => self.use_guarded(None, m, at),
                    Imported::AbsentModule(c) => self.absent_module_at(c, at),
                }
            }
        }
    }

    /// Records a reference of the absent object of class `c` at `span`.
    fn absent_module_at(&mut self, c: SymbolId, span: Span) {
        let class = self.symbols.name(self.u, c, None);
        let module = format!("{}.", class.strip_suffix('#').unwrap_or(&class));
        self.occurrence(span, module, REFERENCE);
    }
}

/// Determines the symbols each selector of the imports in typed source file `file` refers to by
/// name, of a package also the members of its objects and its subpackage (dotty's `member` in an
/// `Import`), of a class also the inherited ones it does not override.
pub fn imported_members(typer: &mut Typer, file: TNodeId) -> FxHashMap<TNodeId, Vec<Imported>> {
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
/// class of an object, a class that gets a constructor proxy as that proxy's companion, and the
/// absent object of a class from TASTy without one; the owners in linearization order, the members
/// of one owner last declared first, as dotty's scopes list them.
fn referenced_members(u: &mut Universe, members: &[SymbolId]) -> Vec<Imported> {
    let mut members = members.to_vec();
    members.chunk_by_mut(|&a, &b| u.symbol(a).owner == u.symbol(b).owner).for_each(|run| run.reverse());
    let mut out = Vec::new();
    for &m in &members {
        if has_absent_module(u, m) {
            out.push(Imported::AbsentModule(m));
        }
        if !u.symbol(m).is_term() && !u.symbol(m).is_package() {
            continue;
        }
        out.push(Imported::Member(m));
        out.extend(u.module_class(m).and_then(|c| u.companion_class(c)).map(Imported::Member));
    }
    let proxied =
        |u: &mut Universe, c: SymbolId| needs_constructor_proxies(u, c) && u.companion_module(c).is_none();
    for &m in &members {
        if proxied(u, m) {
            out.push(Imported::Member(m));
        }
    }
    out
}

/// Determines whether `c` is a top-level class read from a TASTy file of the class path, not
/// compiled in the same run, that has neither an object nor a constructor proxy.
fn has_absent_module(u: &mut Universe, c: SymbolId) -> bool {
    let (kind, owner) = (u.symbol(c).kind, u.symbol(c).owner);
    if kind != Kind::Class || u.is_module_class(c) || !owner.is_some_and(|o| u.symbol(o).is_package()) {
        return false;
    }
    let from_tasty =
        matches!(u.class_origin(c), Some(ClassOrigin::Entry { file, .. }) if file.ends_with(".tasty"));
    from_tasty && !u.is_same_run(c) && !needs_constructor_proxies(u, c) && u.companion_module(c).is_none()
}
