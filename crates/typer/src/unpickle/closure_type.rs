// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The function type of a closure without a target (dotty's `toFunctionType`).

use super::{Refusal, Unpickler};
use crate::pickle::with_own_params;
use crate::tpd::TNodeId;
use crate::typer::dependent_params::mentions_params;
use crate::typer::non_dependent::non_dependent_approx;
use names::{nme, tpnme};
use tasty::{Binder, Kind, SymbolId, Type, TypeId, Universe};

impl Unpickler<'_> {
    /// The function type of the closure of local method `meth`; the `apply` of a polymorphic or
    /// dependent one refers to its own parameters, not to `meth`'s.
    pub fn function_type(&mut self, meth: TNodeId) -> Result<TypeId, Refusal> {
        let s = self.tpd.sym(meth).ok_or("closure of an unknown method read from TASTy")?;
        let info = self.u.info(s);
        if self.u.poly(info).is_some() || self.u.has_erased_params(info) {
            let poly_function = self.u.class_ref(crate::defn::POLY_FUNCTION);
            return Ok(self.with_apply(poly_function, s, info));
        }
        let Some((binder, params, result, contextual)) =
            self.u.method(info).map(|m| (m.binder, m.params.to_vec(), m.result, m.contextual))
        else {
            return Err("closure of a method without parameters read from TASTy");
        };
        let types: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        let dependent = mentions_params(self.u, result, binder, Some(s));
        let approx = match dependent {
            true => non_dependent_approx(self.u, result, &|u, t| param_type(u, t, (binder, &types), s)),
            false => result,
        };
        let kind = if contextual { tpnme::CONTEXT_FUNCTION } else { tpnme::FUNCTION };
        let class = self.class_symbol(&format!("scala.{kind}{}", params.len()))?;
        let function = crate::defn::applied(self.u, class, types.into_iter().chain([approx]).collect());
        Ok(match dependent {
            true => self.with_apply(function, s, info),
            false => function,
        })
    }

    /// `function { def apply: info }`, `info` the type of method `meth`.
    fn with_apply(&mut self, function: TypeId, meth: SymbolId, info: TypeId) -> TypeId {
        let info = with_own_params(self.u, meth, info);
        let apply = self.u.intern_name(nme::APPLY);
        self.u.intern_type(Type::Refined(function, apply, info))
    }
}

/// The type of the parameter `t` refers to, of the method type of binder `binder` and parameter
/// types `types`, or of its method `method`.
fn param_type(
    u: &mut Universe,
    t: TypeId,
    (binder, types): (Binder, &[TypeId]),
    method: SymbolId,
) -> Option<TypeId> {
    match *u.ty(t) {
        Type::Param(b, i) if b == binder => types.get(i as usize).copied(),
        Type::Sym(None, p) if u.symbol(p).kind == Kind::Param && u.symbol(p).owner == Some(method) => {
            Some(u.info(p))
        }
        _ => None,
    }
}
