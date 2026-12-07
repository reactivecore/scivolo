// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/TypeOps.scala

use super::Scopes;
use names::nme;
use tasty::tags::OPAQUE;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

impl Scopes {
    /// Records `sym` as the parameter its owner's type binds: a parameter of the method or type
    /// lambda that is its owner's type, or of one in its result, a match type's case or a type
    /// member's bounds; for a method of a class whose type binds parameters, the class's type
    /// parameters as those of its outermost binder, also for a constructor's parameter, whose
    /// type refers to them through the constructor's type (dotty's `enterParamRef` in
    /// `toSemanticSig`).
    pub fn enter(&mut self, u: &mut Universe, sym: SymbolId) {
        let Some(owner) = u.symbol(sym).owner else { return };
        if u.symbol(owner).name == nme::REFINE_CLASS
            && let Some(defined) = u.symbol(owner).owner
        {
            let info = u.info(defined);
            return self.enter_refined(u, sym, info);
        }
        if u.symbol(owner).kind == Kind::Class {
            if u.symbol(sym).flags.has(OPAQUE)
                && let Some(self_type) = opaque_self_type(u, owner)
            {
                let name = u.symbol(sym).name.clone();
                let n = u.intern_name(&name);
                self.refinements.insert((self_type, n), sym);
            }
            return self.enter_class_params(u, sym, owner);
        }
        if let Some(class) = u.symbol(owner).owner.filter(|&c| u.symbol(c).kind == Kind::Class)
            && u.is_constructor(owner)
        {
            let own = u.symbol(owner).decls.iter().any(|&d| u.symbol(d).kind == Kind::TypeParam);
            self.enter_class_params(u, owner, if own { owner } else { class });
        }
        let info = u.info(owner);
        let param = matches!(u.symbol(sym).kind, Kind::Param | Kind::TypeParam);
        let owner_is_lambda = is_lambda(u.ty(info)) && !u.symbol(owner).kind.is_type();
        self.enter_param_ref(u, sym, info, param || !owner_is_lambda);
    }

    /// Records `sym` as a parameter of binding type `t` or of one inside it, if `may_bind`.
    fn enter_param_ref(&mut self, u: &mut Universe, sym: SymbolId, t: TypeId, may_bind: bool) {
        match *u.ty(t) {
            Type::Method { binder, params, result, .. }
            | Type::Poly { binder, params, result }
            | Type::Lambda { binder, params, result } => {
                self.bind(binder, t);
                let name = &u.symbol(sym).name;
                let found = u.params_of(params).iter().find(|&&(n, _)| u.name(n) == name).map(|&(n, _)| n);
                match found {
                    Some(n) if may_bind => {
                        self.param_refs.insert((binder, n), sym);
                    }
                    _ => self.enter_param_ref(u, sym, result, may_bind),
                }
            }
            Type::Match { cases, .. } => {
                for case in u.types_of(cases).to_vec() {
                    self.enter_param_ref(u, sym, case, may_bind);
                }
            }
            Type::Bounds(lo, hi) => {
                self.enter_param_ref(u, sym, lo, may_bind);
                self.enter_param_ref(u, sym, hi, may_bind);
            }
            Type::Alias(alias) => self.enter_param_ref(u, sym, alias, may_bind),
            _ => {}
        }
    }

    /// Records refinement member `sym` as the member of the outermost refinement in type `t`
    /// named as it: in a recursive type's parent, a type member's bounds, a result, an
    /// intersection's or union's operands (dotty's `enterRefined`).
    fn enter_refined(&mut self, u: &mut Universe, sym: SymbolId, t: TypeId) {
        match *u.ty(t) {
            Type::Refined(..) => {
                let name = u.symbol(sym).name.clone();
                let n = u.intern_name(&name);
                self.refinements.insert((t, n), sym);
            }
            Type::Rec(_, inner) | Type::Alias(inner) | Type::ByName(inner) => {
                self.enter_refined(u, sym, inner)
            }
            Type::Method { result, .. } | Type::Poly { result, .. } | Type::Lambda { result, .. } => {
                self.enter_refined(u, sym, result);
            }
            Type::Bounds(a, b) | Type::And(a, b) | Type::Or(a, b, _) => {
                self.enter_refined(u, sym, a);
                self.enter_refined(u, sym, b);
            }
            _ => {}
        }
    }

    /// Records the type parameters of class or constructor `class` as those of the binding type
    /// that is the type of `sym`, if it is one.
    fn enter_class_params(&mut self, u: &mut Universe, sym: SymbolId, class: SymbolId) {
        let info = u.info(sym);
        let (Type::Method { binder, .. } | Type::Poly { binder, .. } | Type::Lambda { binder, .. }) =
            *u.ty(info)
        else {
            return;
        };
        self.bind(binder, info);
        let decls = u.symbol(class).decls.iter().copied().filter(|&d| u.symbol(d).kind == Kind::TypeParam);
        let mut params = u.type_params(class);
        if params.is_empty() {
            params = decls.collect();
        }
        for param in params {
            let name = u.symbol(param).name.clone();
            let n = u.intern_name(&name);
            self.param_refs.insert((binder, n), param);
        }
    }
}

/// Determines the self type of object class `class` with opaque type members: the object's
/// type refined by each of them, the last outermost (dotty's `givenSelfType` with the opaque
/// aliases `opaqueToBounds` enters).
pub fn opaque_self_type(u: &mut Universe, class: SymbolId) -> Option<TypeId> {
    if !u.is_module_class(class) || u.given_self_type(class).is_some() {
        return None;
    }
    let module = u.source_module(class)?;
    let opaques: Vec<SymbolId> =
        u.symbol(class).decls.iter().copied().filter(|&d| u.symbol(d).flags.has(OPAQUE)).collect();
    if opaques.is_empty() {
        return None;
    }
    let mut t = u.intern_type(Type::Sym(None, module));
    for o in opaques {
        let name = u.symbol(o).name.clone();
        let n = u.intern_name(&name);
        let info = u.info(o);
        t = u.intern_type(Type::Refined(t, n, info));
    }
    Some(t)
}

/// Determines whether `t` is a method type, a polymorphic type or a type lambda (dotty's
/// `LambdaType`).
pub fn is_lambda(t: &Type) -> bool {
    matches!(t, Type::Method { .. } | Type::Poly { .. } | Type::Lambda { .. })
}
