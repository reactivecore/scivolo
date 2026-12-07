// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/TypeOps.scala

use super::{SemanticTypes, Translated, Unsupported, case_of, field, refs};
use crate::semanticdb::proto::Message;
use crate::semanticdb::scopes::{Fake, LinkMode, Linked, WILDCARD};
use tasty::{Binder, NameId, Type, TypeId};

/// The prefix of the names of the wildcard parameters dotty numbers (`_$1`).
const WILDCARD_PARAM_PREFIX: &str = "_$";

impl SemanticTypes<'_> {
    /// Translates type lambda `t` as a `LambdaType` whose parameters are hardlinked: a parameter
    /// the document defines, a fake wildcard for `_`, else a fake type parameter.
    pub(super) fn lambda(&mut self, t: TypeId) -> Translated {
        let Type::Lambda { binder, params, result } = *self.u.ty(t) else { return Err(Unsupported) };
        self.scopes.bind(binder, t);
        let params = self.u.params_of(params).to_vec();
        let syms: Vec<Linked> =
            params.iter().map(|&(name, bounds)| self.lambda_param(binder, name, bounds)).collect();
        let scope = self.scope_in(&syms, LinkMode::Hardlinks)?;
        let result = self.translate(result)?;
        let mut body = Message::default();
        body.optional(field::FIRST, scope.as_ref());
        body.optional(field::SECOND, result.as_ref());
        Ok(Some(case_of(field::LAMBDA, &body)))
    }

    /// Determines the symbol of parameter `name` with bounds `bounds` of type lambda `binder`:
    /// a fake wildcard for `_`, the parameter the document defines, else a fake type parameter;
    /// registers a fake one.
    pub fn lambda_param(&mut self, binder: Binder, name: NameId, bounds: TypeId) -> Linked {
        let owner = self.owner;
        let shown = self.u.name(name);
        if shown == WILDCARD || shown.starts_with(WILDCARD_PARAM_PREFIX) {
            return Linked::Fake(self.scopes.register(Fake::Wildcard { owner, bounds }));
        }
        match self.scopes.param_ref(binder, name) {
            Some(sym) => Linked::Real(sym),
            None => Linked::Fake(self.scopes.register(Fake::TypeParam { owner, name, tp: bounds })),
        }
    }

    /// Translates the reference to parameter `index` of `binder`: a term parameter the
    /// document defines as a `SingleType`, a type parameter as a `TypeRef` to it or to a new
    /// fake type parameter; `Type.Empty` for a term parameter it does not define.
    pub(super) fn param(&mut self, binder: Binder, index: u32) -> Translated {
        let Some(t) = self.scopes.binder(binder) else { return Err(Unsupported) };
        let (Type::Method { params, .. } | Type::Poly { params, .. } | Type::Lambda { params, .. }) =
            *self.u.ty(t)
        else {
            return Err(Unsupported);
        };
        let Some(&(name, info)) = self.u.params_of(params).get(index as usize) else {
            return Err(Unsupported);
        };
        let term = matches!(self.u.ty(t), Type::Method { .. });
        let linked = match (self.scopes.param_ref(binder, name), term) {
            (Some(sym), _) => Linked::Real(sym),
            (None, true) => return Ok(None),
            (None, false) => {
                let owner = self.owner;
                Linked::Fake(self.scopes.register(Fake::TypeParam { owner, name, tp: info }))
            }
        };
        let name = self.linked_name(linked);
        let mut body = Message::default();
        body.string(field::SECOND, &name);
        Ok(Some(case_of(if term { field::SINGLE } else { field::TYPE_REF }, &body)))
    }

    /// Translates the refinement `t` as a `StructuralType` of its flattened parents and its
    /// hardlinked members: those the document defines, else fake refinement members.
    pub(super) fn structural(&mut self, t: TypeId) -> Translated {
        let mut members = Vec::new();
        let mut parent = t;
        while let Type::Refined(p, name, info) = *self.u.ty(parent) {
            members.push((name, info));
            parent = p;
        }
        let mut parents = Vec::new();
        let mut todo = vec![parent];
        while let Some(p) = todo.pop() {
            match *self.u.ty(p) {
                Type::And(a, b) => todo.extend([b, a]),
                _ => parents.push(p),
            }
        }
        let parents = self.all(&parents)?;
        let owner = self.owner;
        let decls: Vec<Linked> = members
            .into_iter()
            .map(|(name, tp)| match self.scopes.refinement(t, name) {
                Some(sym) => Linked::Real(sym),
                None => Linked::Fake(self.scopes.register(Fake::Refinement { owner, name, tp })),
            })
            .collect();
        let mut intersection = Message::default();
        parents.iter().for_each(|p| intersection.message(field::FIRST, p));
        let decls = self.scope_in(&decls, LinkMode::Hardlinks)?;
        let mut body = Message::default();
        body.message(field::STRUCTURAL_TYPE, &case_of(field::INTERSECTION, &intersection));
        body.optional(field::STRUCTURAL_DECLS, decls.as_ref());
        Ok(Some(case_of(field::STRUCTURAL, &body)))
    }

    /// Translates `tycon` applied to `args`, a wildcard argument as a reference to a fake
    /// wildcard of its bounds, not registered, and the whole as an `ExistentialType` hardlinking
    /// those wildcards if there are any.
    pub(super) fn applied(&mut self, tycon: TypeId, args: Vec<TypeId>) -> Translated {
        let mut wildcards = Vec::new();
        let mut sargs = Vec::new();
        for arg in args {
            let Type::Bounds(..) = self.u.ty(arg) else {
                if matches!(self.u.ty(arg), Type::Wildcard(_)) {
                    return Err(Unsupported);
                }
                sargs.push(self.translate(arg)?.unwrap_or_default());
                continue;
            };
            let id = self.scopes.make(Fake::Wildcard { owner: self.owner, bounds: arg });
            let name = self.linked_name(Linked::Fake(id));
            wildcards.push(Linked::Fake(id));
            let mut body = Message::default();
            body.string(field::SECOND, &name);
            sargs.push(case_of(field::TYPE_REF, &body));
        }
        let applied = match self.translate(tycon)? {
            Some(reference) => refs::with_arguments(reference, &sargs),
            None => None,
        };
        if wildcards.is_empty() {
            return Ok(applied);
        }
        let decls = self.scope_in(&wildcards, LinkMode::Hardlinks)?;
        let mut body = Message::default();
        body.optional(field::FIRST, applied.as_ref());
        body.optional(field::EXISTENTIAL_DECLS, decls.as_ref());
        Ok(Some(case_of(field::EXISTENTIAL, &body)))
    }
}
