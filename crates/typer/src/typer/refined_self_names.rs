// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Simple names that only a refinement of an enclosing class's self type declares, as `extra` in
//! `trait T { self: Env { def extra: Int } => def r = extra }`.

use super::find_ref::{AMBIGUOUS_REFERENCE, Hit, Name};
use super::{Pt, Refusal, Typer};
use crate::ctx::{Ctx, Level, LevelId};
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::{NodeId, TName, Tree};
use tasty::{Kind, SymbolId, Type, TypeId};

/// Why `find_ref` stops at a class whose self type refines the name: it has no symbol.
pub const REFINED_SELF: Refusal = Refusal::gap("member of a refined self type");

impl Typer<'_> {
    /// Checks in `find_ref` that level `l`, which defines no `name`, is no class whose self type
    /// refines it: else `REFINED_SELF`, ambiguous if an import of an inner scope supplies the name
    /// (`prev`); one in the class's template is shadowed.
    pub fn check_no_refined_self(
        &mut self,
        l: LevelId,
        name: Name,
        prev: Option<&Hit>,
    ) -> Result<(), Refusal> {
        if self.refined_self(l, name).is_none() {
            return Ok(());
        }
        let scope = self.levels.def_scope(l);
        Err(if prev.is_some_and(|h| h.scope != scope) { AMBIGUOUS_REFERENCE } else { REFINED_SELF })
    }

    /// Types identifier `id` named `name`, for which `find_ref` gave `REFINED_SELF`, as the
    /// selection `C.this.name` from the class `C` it stopped at.
    pub fn refined_self_ident(&mut self, id: NodeId, name: TName, pt: Pt, ctx: Ctx) -> TNodeId {
        let text = self.text(name.name).to_owned();
        let name_of = Name { text: &text, is_type: name.is_type };
        let Some((cls, _)) = self.enclosing_refined_self(name_of, ctx) else {
            return self.unsupported(id, REFINED_SELF);
        };
        let span = self.ast.span(id);
        let class = crate::defn::type_ref(self.u, cls);
        let this = self.build().this(class, span);
        let qualifier = self.spliced(this);
        let select = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(select, span);
        if self.dynamic.lhs == Some(id) {
            self.dynamic.lhs = Some(select);
        }
        self.typed(select, pt, ctx)
    }

    /// Whether term `name`, for which `find_ref` gave `REFINED_SELF`, takes no argument: it is no
    /// method with parameters and its type has no `apply`, so `x.name` is no call of it.
    pub fn refined_self_takes_no_argument(&mut self, name: &str, ctx: Ctx) -> bool {
        let Some((_, info)) = self.enclosing_refined_self(Name { text: name, is_type: false }, ctx) else {
            return false;
        };
        let value = match *self.u.ty(info) {
            Type::Method { .. } | Type::Poly { .. } => return false,
            Type::ByName(t) => t,
            _ => info,
        };
        self.type_members(value, nme::APPLY).is_empty()
    }

    /// The innermost class enclosing `ctx` whose self type refines `name`, and the refinement.
    fn enclosing_refined_self(&mut self, name: Name, ctx: Ctx) -> Option<(SymbolId, TypeId)> {
        let mut level = Some(ctx.level);
        while let Some(l) = level {
            if let Some(found) = self.refined_self(l, name) {
                return Some(found);
            }
            level = self.levels.outer(l);
        }
        None
    }

    /// The class whose members level `l` holds if a refinement of its given self type declares
    /// `name`, and that refinement.
    fn refined_self(&mut self, l: LevelId, name: Name) -> Option<(SymbolId, TypeId)> {
        let Level::Members(cls) = *self.levels.get(l) else { return None };
        if self.u.symbol(cls).kind != Kind::Class {
            return None;
        }
        self.ensure_self(cls);
        self.u.given_self_type(cls)?;
        let self_type = self.u.self_type(cls);
        let text = self.u.intern_name(name.text);
        let info = match name.is_type {
            true => self.u.refinement_named(self_type, text),
            false => self.u.refinement_or_bound_named(self_type, text),
        };
        info.map(|info| (cls, info))
    }
}
