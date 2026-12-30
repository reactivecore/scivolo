// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The paths of imports, typed when a lookup first needs them (dotty's `typedImport`).

use super::Typer;
use super::imports::{ImportEntry, ImportInfo};
use crate::ctx::{Ctx, Level, LevelId};
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{NodeId, Tree};
use tasty::{SymbolId, Type, TypeId};

/// The levels of imports, nested packages and `this(...)` arguments, and the import path being
/// typed.
#[derive(Default)]
pub struct ScopeLevels {
    /// While an import path is typed, the classes of the objects on it, completed after it.
    pub path_objects: Option<Vec<SymbolId>>,
    /// While an import path is typed, the level of the context it is typed in.
    pub path_level: Option<LevelId>,
    /// The level of the constructor body each context of `this(...)` arguments was made from.
    pub this_call_bodies: FxHashMap<LevelId, LevelId>,
    /// The levels of classes in contexts of the inlining phase, which see neither the name nor the
    /// type of the class's self (dotty's `Context.denotNamed`).
    pub plain_classes: FxHashSet<LevelId>,
    /// The level each import tree opens.
    pub imports: FxHashMap<NodeId, LevelId>,
    /// The level of each nested package clause, whose statements are indexed with the enclosing ones.
    pub packages: FxHashMap<NodeId, LevelId>,
}

impl Typer<'_> {
    /// Determines the level an implicit search in `ctx` starts at: for the path of an import in a
    /// block, as `import n.*` in `{ given M = m; import n.* }` with `def n(using M)`, the level
    /// outside the block, its givens and earlier imports left out (dotty's `inferImplicit` for an
    /// import owner).
    pub fn implicit_search_start(&self, ctx: Ctx) -> Option<LevelId> {
        if self.scope_levels.path_level != Some(ctx.level) {
            return Some(ctx.level);
        }
        let mut l = ctx.level;
        while let Level::Import(_) = self.levels.get(l) {
            l = self.levels.outer(l)?;
        }
        match self.levels.get(l) {
            Level::Scope(_) => self.levels.outer(l),
            _ => Some(ctx.level),
        }
    }

    /// Determines the info of import `i`, its path typed if not yet. A lookup through `i` while
    /// its path is typed, unless `wild_import_ref` skips `i`, types the path again once; `None`
    /// for a lookup through `i` during that typing. Refuses that lookup when the path
    /// selects a member of a term, as `import B.C.*` in an object that `B` exports (dotty's cyclic
    /// reference involving the import).
    pub fn import_info(&mut self, i: usize) -> Option<&ImportInfo> {
        let pending = match self.imports[i] {
            ImportEntry::Pending { tree, ctx } => Some((tree, ctx, false)),
            ImportEntry::Completing { tree, ctx, again: false, .. } => Some((tree, ctx, true)),
            ImportEntry::Completing { .. } | ImportEntry::Done(_) => None,
        };
        if let Some((tree, ctx, again)) = pending {
            let object_classes = self.object_classes_completing;
            self.imports[i] = ImportEntry::Completing { tree, ctx, again, object_classes };
            let outer = self.scope_levels.path_objects.replace(Vec::new());
            let info = self.typed_import_path(tree, ctx);
            let classes = std::mem::replace(&mut self.scope_levels.path_objects, outer).unwrap_or_default();
            if again && let Some(expr) = info.expr.filter(|&e| self.selects_from_term(e)) {
                self.unsupported_tree(self.tpd.span(expr), "cyclic reference involving an import");
            }
            self.imports[i] = ImportEntry::Done(info);
            self.complete_import_path_objects(classes);
        }
        match &self.imports[i] {
            ImportEntry::Done(info) => Some(info),
            _ => None,
        }
    }

    /// Determines the type `tpe` of a name import `i` supplies as dotty's quotes see it, through
    /// the import's path with its packages as references through it (`package_path_type`):
    /// `duration` of `import scala.concurrent.duration` as
    /// `TermRef(TermRef(TermRef(<root>.this, scala), concurrent), duration)`, and `math` of the
    /// root import of `scala` as `TermRef(TermRef(<root>.this, scala), math)`. `None` for a
    /// name whose type is that already.
    pub fn imported_path_type(&mut self, i: usize, tpe: TypeId) -> Option<TypeId> {
        let info = self.import_info(i)?;
        let (qual, expr) = (info.qual, info.expr);
        let path = expr.and_then(|e| crate::package_paths::package_path_type(self.u, &self.tpd, e));

        let root = self.u.root();
        match *self.u.ty(tpe) {
            Type::Package(p) if matches!(*self.u.ty(qual), Type::Package(q) if q != root || path.is_some()) =>
            {
                let name = self.u.symbol(p).name.clone();
                let name = self.u.intern_name(&name);
                Some(self.u.intern_type(Type::TermRef(path.unwrap_or(qual), name)))
            }
            Type::Sym(Some(prefix), s) if prefix == qual => {
                Some(self.u.intern_type(Type::Sym(Some(path?), s)))
            }
            _ => None,
        }
    }

    /// Completes `classes`, the classes of the objects on a typed import path, or leaves them to
    /// the import path around it.
    fn complete_import_path_objects(&mut self, classes: Vec<SymbolId>) {
        match &mut self.scope_levels.path_objects {
            Some(outer) => outer.extend(classes),
            None => classes.into_iter().for_each(|c| self.complete(c)),
        }
    }

    /// Whether typed path `path` selects a member of a term other than a package.
    fn selects_from_term(&self, path: TNodeId) -> bool {
        let T::Select { qualifier, .. } = *self.tpd.tree(path) else { return false };
        !self.tpd.sym(qualifier).is_some_and(|s| self.u.symbol(s).kind == tasty::Kind::Package)
    }

    fn typed_import_path(&mut self, tree: NodeId, ctx: Ctx) -> ImportInfo {
        let Tree::Import { expr, selectors } = *self.ast.tree(tree) else { unreachable!() };
        let outer = self.scope_levels.path_level.replace(ctx.level);
        let (errors, reports) = (self.diags.error_count(), self.reports);
        let typed = self.typed_import_qualifier(tree, expr, ctx.with_mode(crate::ctx::Mode::QUALIFIER));
        self.scope_levels.path_level = outer;
        let package = self.tpd.sym(typed).is_some_and(|s| self.u.symbol(s).kind == tasty::Kind::Package);
        let refused = self.reports > reports && self.unsupported.is_some();
        let checked = !package && self.diags.error_count() == errors && !refused;
        let tpe = self.tpd.tpe(typed);
        if checked && !self.is_stable_path(typed) && !super::stability::is_stable_path(self.u, tpe) {
            self.check_stable_prefix(typed, super::type_prefix::IMPORT_PREFIX, ctx);
        } else if checked && !self.is_idempotent_expr(typed) && !matches!(self.u.ty(tpe), Type::Error) {
            self.error(expr, "import prefix is not a pure expression");
        } else if checked {
            self.check_realizable_path(typed);
        }
        let qual = self.import_qual(typed);
        self.check_language_path(expr, qual);
        let selectors = self.selectors(selectors, ctx);
        let owner = Some(ctx.owner);
        ImportInfo { qual, selectors, expr: Some(typed), owner, tree: Some(tree) }
    }
}
