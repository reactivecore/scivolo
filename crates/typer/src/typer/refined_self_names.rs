// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Simple names that only a refinement of an enclosing class's self type declares, as `extra` in
//! `trait T { self: Env { def extra: Int } => def r = extra }`.

use super::find_ref::{AMBIGUOUS_REFERENCE, Hit, Name};
use super::{Pt, Refusal, Typer};
use crate::ctx::{Ctx, Level, LevelId, Mode};
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, TName, Tree};
use tasty::{Kind, SymbolId};

/// Why `find_ref` stops at a class whose self type refines the name: it has no symbol.
pub const REFINED_SELF: Refusal = Refusal::gap("member of a refined self type");

impl Typer<'_> {
    /// Checks in `find_ref` that level `l`, which defines no `name`, is no class whose self type
    /// refines it: else `REFINED_SELF`, ambiguous if an import of an inner scope supplies the name
    /// (`prev`); one in the class's template is shadowed. A refinement is no extension method.
    pub fn check_no_refined_self(
        &mut self,
        l: LevelId,
        name: Name,
        prev: Option<&Hit>,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        if name.is_type || ctx.mode.is(Mode::EXTENSION_METHOD) || self.refined_self(l, name.text).is_none() {
            return Ok(());
        }
        let scope = self.levels.def_scope(l);
        Err(if prev.is_some_and(|h| h.scope != scope) { AMBIGUOUS_REFERENCE } else { REFINED_SELF })
    }

    /// Types identifier `id` named `name`, for which `find_ref` gave `REFINED_SELF`, as the
    /// selection `C.this.name` from the class `C` it stopped at.
    pub fn refined_self_ident(&mut self, id: NodeId, name: TName, pt: Pt, ctx: Ctx) -> TNodeId {
        let text = self.text(name.name).to_owned();
        let mut level = Some(ctx.level);
        while let Some(l) = level {
            if let Some(cls) = self.refined_self(l, &text) {
                let span = self.ast.span(id);
                let class = crate::defn::type_ref(self.u, cls);
                let this = self.build().this(class, span);
                let qualifier = self.spliced(this);
                let select = self.ast.node(Tree::Select { qualifier, name });
                self.ast.with_span(select, span);
                return self.typed(select, pt, ctx);
            }
            level = self.levels.outer(l);
        }
        self.unsupported(id, REFINED_SELF)
    }

    /// The class whose members level `l` holds if a refinement of its given self type declares
    /// term `name`.
    fn refined_self(&mut self, l: LevelId, name: &str) -> Option<SymbolId> {
        let Level::Members(cls) = *self.levels.get(l) else { return None };
        if self.u.symbol(cls).kind != Kind::Class {
            return None;
        }
        self.ensure_self(cls);
        self.u.given_self_type(cls)?;
        let self_type = self.u.self_type(cls);
        let name = self.u.intern_name(name);
        self.u.refinement_or_bound_named(self_type, name).map(|_| cls)
    }
}
