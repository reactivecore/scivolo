// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//! The types of members as dotty's unpickler forms them, which `Symbol.info` and
//! `TypeRepr.memberType` give.

use crate::host::Host;
use tasty::{Kind, NameId, SymbolId, Type, TypeId};

impl Host {
    /// Gives type `t` of member `s` as dotty forms it: applications of eta-expansion aliases as
    /// their classes' (`scala.List[A]` as `scala.collection.immutable.List[A]`, dotty's
    /// `appliedTo`); in a method's type, its own type and value parameters as parameter
    /// references of their clauses (dotty's `PolyType.fromParams`, `MethodType.fromSymbols`) and
    /// a repeated parameter `Seq[T] @Repeated` as `<repeated>[T]` (dotty's `annotatedToRepeated`).
    pub fn as_dotty_info(&mut self, s: SymbolId, t: TypeId) -> TypeId {
        let t = self.u.applications_reduced(t);
        match self.u.symbol(s).kind {
            Kind::Def => self.own_params_as_refs(s, t),
            _ => t,
        }
    }

    /// Method type `t` of `method`, its clauses from the first on, with the references to the
    /// parameter symbols of `method` replaced by parameter references and its repeated parameters
    /// as `<repeated>[T]`.
    fn own_params_as_refs(&mut self, method: SymbolId, t: TypeId) -> TypeId {
        let (binder, params, result) = match *self.u.ty(t) {
            Type::Poly { binder, params, result } | Type::Method { binder, params, result, .. } => {
                (binder, self.u.params_of(params).to_vec(), result)
            }
            _ => return t,
        };
        let kind = if self.u.poly(t).is_some() { Kind::TypeParam } else { Kind::Param };
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let mut as_ref = |u: &mut tasty::Universe, x: TypeId| {
            let Type::Sym(_, p) = *u.ty(x) else { return None };
            if u.symbol(p).owner != Some(method) || u.symbol(p).kind != kind {
                return None;
            }
            let i = names.iter().position(|&n| u.name(n) == u.symbol(p).name)?;
            Some(u.intern_type(Type::Param(binder, i as u32)))
        };
        let result = self.own_params_as_refs(method, result);
        let result = self.u.map_type(result, &mut as_ref);
        let params: Vec<(NameId, TypeId)> = params
            .into_iter()
            .map(|(n, p)| {
                let p = self.u.map_type(p, &mut as_ref);
                (n, self.annotated_to_repeated(p))
            })
            .collect();
        match *self.u.ty(t) {
            Type::Method { implicit, contextual, .. } => {
                self.u.intern_method(binder, &params, result, implicit, contextual)
            }
            _ => self.u.intern_poly(binder, &params, result),
        }
    }

    /// Repeated parameter type `Seq[T] @Repeated` or `Array[T] @Repeated` as `<repeated>[T]`, else
    /// `p`.
    fn annotated_to_repeated(&mut self, p: TypeId) -> TypeId {
        if !matches!(self.u.ty(p), Type::Annotated(..)) {
            return p;
        }
        let Some(elem) = self.u.repeated_elem(p) else { return p };
        let repeated = self.u.repeated_class();
        self.u.intern_applied(repeated, &[elem])
    }
}
