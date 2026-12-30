// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Type names that an import takes from a refinement of its path's type, as `Q` after
//! `import p.*` of `val p: A { type Q = String }`.

use super::find_ref::Name;
use super::imports::ImportEntry;
use super::{Refusal, Typer};
use crate::ctx::{Ctx, Level, LevelId};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, TName};
use tasty::{NameId, Type, TypeId};

/// Why `find_ref` stops at an import whose path's type refines the type name: it has no symbol.
pub const REFINED_IMPORT: Refusal = Refusal::gap("type member of a refinement through an import");
/// The refusal of a name such an import and an outer scope both give.
const REFINED_IMPORT_AND_OUTER: Refusal =
    Refusal::gap("type member of a refinement through an import, defined in an outer scope too");

impl Typer<'_> {
    /// Checks in `find_ref` that import `i` at level `l`, which supplies no symbol for `name`, takes no
    /// type of that name from a refinement, unless an inner scope gives the name (`shadowed`): else
    /// `REFINED_IMPORT`, or a refusal if a definition or a named import of an outer scope gives the
    /// name too, which may take precedence.
    pub fn check_no_refined_import(
        &mut self,
        (l, i): (LevelId, usize),
        name: Name,
        shadowed: bool,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        if !name.is_type || shadowed || self.refined_import(i, name.text).is_none() {
            return Ok(());
        }
        let outer = self.levels.outer(l).map(|level| Ctx { level, ..ctx });
        let named = self.levels.outer(l).is_some_and(|l| self.named_import_level(l, name).is_some());
        Err(match outer.map(|ctx| self.find_ref(name.text, true, ctx)) {
            None | Some(Ok(None)) => REFINED_IMPORT,
            Some(Ok(Some(found))) if found.import.is_some() && !named => REFINED_IMPORT,
            _ => REFINED_IMPORT_AND_OUTER,
        })
    }

    /// Types type identifier `id` named `name`, for which `find_ref` gave `REFINED_IMPORT`, as the
    /// type member of the path of the innermost import that supplies it.
    pub fn refined_import_ident(&mut self, id: NodeId, name: TName, ctx: Ctx) -> TNodeId {
        let text = self.text(name.name).to_owned();
        let mut level = Some(ctx.level);
        while let Some(l) = level {
            if let Level::Import(i) = *self.levels.get(l)
                && let Some((path, member)) = self.refined_import(i, &text)
            {
                let tpe = self.u.intern_type(Type::TypeRef(path, member));
                return self.tpd.node(T::Ident { name }, self.ast.span(id), Some(tpe), None);
            }
            level = self.levels.outer(l);
        }
        self.unsupported(id, REFINED_IMPORT)
    }

    /// Finds the path of import `i` and its type member imported as `name`, if the path is typed
    /// and only a refinement of its type declares the member.
    fn refined_import(&mut self, i: usize, name: &str) -> Option<(TypeId, NameId)> {
        if self.is_root_import(i) {
            return None;
        }
        let ImportEntry::Done(info) = &self.imports[i] else { return None };
        let named = info.selectors.iter().find(|s| s.rename == name && s.rename != nme::WILDCARD);
        let member = match named {
            Some(selector) => selector.name.clone(),
            None if info.wildcard_imports(name) => name.to_owned(),
            None => return None,
        };
        let path = info.qual;
        let object = self.u.sym_of(path).is_some_and(|s| self.u.is_module(s));
        if object
            || !matches!(*self.u.ty(path), Type::Sym(..) | Type::TermRef(..) | Type::This(_))
            || self.type_members(path, &member).iter().any(|&s| self.u.is_type_symbol(s))
        {
            return None;
        }
        let member = self.u.intern_name(&member);
        self.u.refinement_named(path, member).map(|_| (path, member))
    }
}
