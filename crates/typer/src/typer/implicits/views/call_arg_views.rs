//! Whether a view gives a class a member that may take the argument of a call, decided without
//! searching.

use super::super::super::Typer;
use crate::ctx::Ctx;
use tasty::{Binding, Kind, SymbolId, TypeId};

/// An argument of a call: its position and its type.
#[derive(Clone, Copy)]
pub struct CallArg {
    pub index: usize,
    pub found: TypeId,
}

impl Typer<'_> {
    /// Tells whether implicit method `view`, of one explicit parameter, converts to a class whose
    /// members `name`, one at least, all take no `arg`: their parameter at its position is of a
    /// class `arg`'s type `excludes`, without a view to it, and none is repeated, as `concat` of
    /// `StringOps` for an `Int` (dotty's `FunProto.isMatchedBy` in `SelectionProto.isMatchedBy`).
    pub fn view_misses_arg(&mut self, view: SymbolId, name: &str, arg: CallArg, ctx: Ctx) -> bool {
        if self.u.symbol(view).is_extension() {
            return false;
        }
        self.complete(view);
        let info = self.u.info(view);
        let info = self.u.strip_poly(info);
        let Some(Binding { params, result, implicit: false, .. }) = self.u.method(info) else { return false };
        let [_] = params[..] else { return false };
        let result = self.types().strip_implicit(result);
        let Some(class) = self.types().direct_class(result) else { return false };
        let members = self.class_members(class, name);
        !members.is_empty() && members.into_iter().all(|m| self.misses_arg(m, arg, ctx))
    }

    /// Whether method `m`, not an extension method, takes no `arg` in its first parameter list.
    fn misses_arg(&mut self, m: SymbolId, arg: CallArg, ctx: Ctx) -> bool {
        let sym = self.u.symbol(m);
        if sym.is_extension() || sym.kind != Kind::Def {
            return false;
        }
        self.complete(m);
        let info = self.u.info(m);
        let info = self.u.strip_poly(info);
        let Some(Binding { params, implicit: false, .. }) = self.u.method(info) else { return false };
        let params: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        let Some(&param) = params.get(arg.index) else { return false };
        params.into_iter().all(|p| self.repeated_elem(p).is_none())
            && self.excludes(param, arg.found)
            && !self.view_may_apply(arg.found, param, ctx)
    }

    /// Tells whether no class `found` is made of derives from the class of `param`, so that
    /// `found` conforms to `param` for no type arguments.
    fn excludes(&mut self, param: TypeId, found: TypeId) -> bool {
        let param = self.u.dealias(param);
        let Some(p) = self.types().direct_class(param) else { return false };
        let Some(classes) = self.found_classes(found) else { return false };
        let b = self.u.defn();
        let (nothing, null) = (b.nothing, b.null);
        classes.into_iter().all(|c| c != nothing && c != null && !self.u.derives_from(c, p))
    }
}
