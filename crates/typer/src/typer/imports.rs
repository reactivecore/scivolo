// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportInfo.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Imports: what an import makes visible (dotty's `ImportInfo`, `typedImport`, and the import
//! side of `findRef`: `namedImportRef`, `wildImportRef`, `selection`).

use super::Typer;
use super::idents::Found;
use crate::ctx::{Ctx, Level, LevelId};
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::NodeId;
use tasty::{SymbolId, TypeId, defn};

/// A selector `name => rename`; `name` empty for `given`, `rename` `_` for an unimport; the
/// typed bound of a `given T`.
pub struct Selector {
    pub name: String,
    pub rename: String,
    pub bound: Option<TNodeId>,
}

pub struct ImportInfo {
    /// The type of the imported path.
    pub qual: TypeId,
    pub selectors: Vec<Selector>,
    /// The typed path; `None` for a root import.
    pub expr: Option<TNodeId>,
    /// The owner of the context the import is in; `None` for a root import.
    pub owner: Option<SymbolId>,
    /// The import; `None` for a root import and an import of a typed path.
    pub tree: Option<NodeId>,
}

impl ImportInfo {
    fn has(&self, name: &str) -> bool {
        self.selectors.iter().any(|s| s.name == name)
    }

    /// Whether a member named `name` is imported by a wildcard: not renamed by a selector
    /// (dotty's `isWildcardImport` and `excluded`).
    pub fn wildcard_imports(&self, name: &str) -> bool {
        let renamed = self.selectors.iter().any(|s| s.name == name && s.rename != s.name);
        (self.has(nme::WILDCARD) || self.has("")) && name != nme::CONSTRUCTOR && !renamed
    }
}

/// An import of a unit: its tree and the context its path is typed in, or what it imports.
pub enum ImportEntry {
    Pending {
        tree: NodeId,
        ctx: Ctx,
    },
    /// An import whose path is being typed; `again` once a lookup during that typing types it
    /// again, `object_classes` the `object_classes_completing` when the typing began.
    Completing {
        tree: NodeId,
        ctx: Ctx,
        again: bool,
        object_classes: u32,
    },
    Done(ImportInfo),
}

impl ImportEntry {
    /// The import tree, if the import has one.
    pub fn tree(&self) -> Option<NodeId> {
        match self {
            ImportEntry::Pending { tree, .. } | ImportEntry::Completing { tree, .. } => Some(*tree),
            ImportEntry::Done(info) => info.tree,
        }
    }

    /// The import tree, if the import's path is not typed yet or being typed.
    pub fn untyped(&self) -> Option<NodeId> {
        match self {
            ImportEntry::Pending { tree, .. } | ImportEntry::Completing { tree, .. } => Some(*tree),
            ImportEntry::Done(_) => None,
        }
    }
}

impl Typer<'_> {
    /// A level for import `tree`, whose path is typed in `ctx` when first needed.
    pub fn import_level(&mut self, tree: NodeId, ctx: Ctx) -> LevelId {
        self.imports.push(ImportEntry::Pending { tree, ctx });
        let level = self.levels.push(Some(ctx.level), Level::Import(self.imports.len() - 1));
        self.scope_levels.imports.insert(tree, level);
        level
    }

    /// A root import of all members of `qual`.
    pub fn root_import(&mut self, outer: Option<LevelId>, qual: TypeId) -> LevelId {
        let selector =
            |name: &str, rename: &str| Selector { name: name.into(), rename: rename.into(), bound: None };
        let mut selectors = vec![selector(nme::WILDCARD, nme::WILDCARD), selector("", "")];
        if self.import_site(qual) == Some(self.defn.predef) {
            selectors.insert(0, selector(nme::ANY2STRINGADD, nme::WILDCARD));
        }
        let info = ImportInfo { qual, selectors, expr: None, owner: None, tree: None };
        self.imports.push(ImportEntry::Done(info));
        self.levels.push(outer, Level::Import(self.imports.len() - 1))
    }

    /// Makes the root imports of `old` import `new` instead.
    pub fn replace_root_imports(&mut self, old: SymbolId, new: SymbolId) {
        let qual = crate::defn::type_ref(self.u, new);
        for entry in &mut self.imports {
            if let ImportEntry::Done(info) = entry
                && info.tree.is_none()
                && matches!(*self.u.ty(info.qual), tasty::Type::Sym(_, s) if s == old)
            {
                info.qual = qual;
            }
        }
        self.implicit_memos.imported.clear();
    }

    /// The term symbol an import's path of type `qual` refers to.
    pub fn import_site(&self, qual: TypeId) -> Option<SymbolId> {
        match *self.u.ty(qual) {
            tasty::Type::Sym(_, s) => Some(s),
            _ => self.u.package_of(qual),
        }
    }

    /// The root import that import `i` hides when it does not supply a name: `Predef`'s, if `i`
    /// imports from `Predef` (dotty's `ImportInfo.unimported`).
    pub fn unimported(&mut self, i: usize) -> Option<SymbolId> {
        if self.is_root_import(i) || !self.may_unimport(i) {
            return None;
        }
        let qual = self.import_info(i)?.qual;
        self.import_site(qual).filter(|&s| s == self.defn.predef)
    }

    /// The term symbol root import `i` imports from.
    pub fn root_site(&self, i: usize) -> Option<SymbolId> {
        match &self.imports[i] {
            ImportEntry::Done(info) => self.import_site(info.qual),
            _ => None,
        }
    }

    /// Whether import `i` is one of the imports every unit starts with.
    pub fn is_root_import(&self, i: usize) -> bool {
        matches!(&self.imports[i], ImportEntry::Done(ImportInfo { expr: None, .. }))
    }

    /// The members named `member` of import `i`'s path; for a wildcard, the givens only if a
    /// `given` selector imports them and the others only if it is a `_` wildcard (dotty's
    /// `selection`). Of an erroneous path, every name is an error without symbols, as dotty's
    /// members of an error type, which are no givens. On Scala.js, class `js.|` is not imported,
    /// so that `A | B` stays a union (`isScalaJsPseudoUnion`); its object is.
    fn selection(&mut self, i: usize, member: &str, is_type: bool, wildcard: bool) -> Option<Found> {
        let info = self.import_info(i)?;
        let (qual, plain_wild) = (info.qual, info.has(nme::WILDCARD));
        if *self.u.ty(qual) == tasty::Type::Error {
            let error = Found { prefix: Some(qual), syms: Vec::new(), import: Some(i) };
            return (!wildcard || plain_wild).then_some(error);
        }
        let mut syms: Vec<SymbolId> = self.type_members(qual, member);
        let js_union =
            |u: &tasty::Universe, s| is_type && u.modes.scala_js && u.full_name(s) == defn::PSEUDO_UNION;
        syms.retain(|&s| self.u.is_type_symbol(s) == is_type && !js_union(self.u, s));
        if wildcard {
            let mut kept = Vec::new();
            for s in syms {
                let given = self.u.symbol(s).flags.has(tasty::tags::GIVEN);
                if if given { self.imports_given(i, s) } else { plain_wild } {
                    kept.push(s);
                }
            }
            syms = kept;
        }
        (!syms.is_empty()).then_some(Found { prefix: Some(qual), syms, import: Some(i) })
    }

    /// What import `i` names `name` explicitly, if anything (dotty's `namedImportRef`).
    pub fn named_import_ref(&mut self, i: usize, name: &str, is_type: bool) -> Option<Found> {
        if !self.may_import_named(i, name) {
            return None;
        }
        let info = self.import_info(i)?;
        let member =
            info.selectors.iter().find(|s| s.rename == name && s.rename != nme::WILDCARD)?.name.clone();
        self.selection(i, &member, is_type, false)
    }

    /// What import `i` makes visible as `name` by a wildcard (dotty's `wildImportRef`): nothing
    /// while its path is typed (`!importSym.isCompleting` of `findRef`), except inside the class
    /// of an object completed with the object's value since, where the path is typed again.
    pub fn wild_import_ref(&mut self, i: usize, name: &str, is_type: bool) -> Option<Found> {
        let completing = matches!(self.imports[i], ImportEntry::Completing { object_classes, .. }
            if object_classes == self.object_classes_completing);
        if completing || !self.may_import_wild(i) {
            return None;
        }
        let visible = self.import_info(i)?.wildcard_imports(name);
        visible.then(|| self.selection(i, name, is_type, true))?
    }
}
