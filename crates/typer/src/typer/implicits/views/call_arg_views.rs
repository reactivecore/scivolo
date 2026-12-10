//! Whether an extension method or a view may give a class a member, one that may take the
//! argument a call's mismatch is reported for, decided without searching.

use super::super::super::Typer;
use super::super::super::mismatch_args::CallArg;
use super::root_members::finds_completing;
use crate::ctx::Ctx;
use tasty::{Binding, Kind, SymbolId, TypeId};

impl Typer<'_> {
    /// Tells whether an extension method or implicit view may give class `q` of type `site`
    /// member `name` in `ctx`, as dotty's `tryExtensionOrConversion` tries: an extension method
    /// visible by its name, else `may_view_member`, for `arg` if given; import suggestions left
    /// out.
    pub fn may_extend_or_view(
        &mut self,
        (q, site): (SymbolId, TypeId),
        name: &str,
        arg: Option<CallArg>,
        ctx: Ctx,
    ) -> bool {
        self.extension_visible(name, ctx)
            || finds_completing(self, name, ctx)
            || self.may_view_member(q, site, name, arg, ctx)
    }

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
}
