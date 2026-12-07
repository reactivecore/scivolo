// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/TypeOps.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Signature.scala

//! The SemanticDB `Signature` of a symbol (dotty's `toSemanticSig`).

mod decls;
mod links;

use super::proto::Message;
use super::scopes::{Linked, opaque_self_type};
use super::types::{SemanticTypes, Unsupported};
use decls::class_decls;
use tasty::tags::TEMPLATE;
use tasty::{Kind, SymbolId, Type, TypeId};

/// The field numbers of the cases of a `Signature` and of their fields.
mod field {
    pub const CLASS: u32 = 1;
    pub const METHOD: u32 = 2;
    pub const TYPE: u32 = 3;
    pub const VALUE: u32 = 4;
    /// The type parameters of a class, method or type signature, and a value's type.
    pub const FIRST: u32 = 1;
    /// The parents of a class, the parameter lists of a method, the lower bound of a type.
    pub const SECOND: u32 = 2;
    /// The self type of a class, the return type of a method, the upper bound of a type.
    pub const THIRD: u32 = 3;
    /// The declarations of a class.
    pub const DECLARATIONS: u32 = 4;
}

/// The case of a signature, told by its encoded message's case.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignatureCase {
    Class,
    Method,
    Type,
    Value,
}

impl SignatureCase {
    /// Determines the case of encoded signature `m`.
    pub fn of(m: &Message) -> Option<SignatureCase> {
        let cases = [field::CLASS, field::METHOD, field::TYPE, field::VALUE];
        let all = [SignatureCase::Class, SignatureCase::Method, SignatureCase::Type, SignatureCase::Value];
        cases.into_iter().zip(all).find(|&(c, _)| m.only_field(c).is_some()).map(|(_, s)| s)
    }
}

impl SemanticTypes<'_> {
    /// Translates `t`, the type of `sym` or of a fake symbol `sym` owns, as a signature: a
    /// class's by its type parameters, parents, self type and declarations; a method's by its
    /// type parameters, parameter lists and result; type bounds by the parameters of their
    /// lambdas and their results; else a value's. Records `sym` as a parameter first (dotty's
    /// `toSemanticSig`).
    pub fn signature(&mut self, sym: SymbolId, t: TypeId) -> Result<Message, Unsupported> {
        let saved = std::mem::replace(&mut self.owner, sym);
        self.scopes.enter(self.u, sym);
        let out = match *self.u.ty(t) {
            Type::Other(TEMPLATE) if self.u.symbol(sym).kind == Kind::Class => self.class_signature(sym),
            Type::Method { .. } | Type::Poly { .. } => self.method_signature(t),
            Type::Bounds(lo, hi) => self.type_signature(lo, hi),
            Type::Alias(alias) => self.type_signature(alias, alias),
            Type::Lambda { result, .. } => match *self.u.ty(result) {
                Type::Bounds(lo, hi) => self.lambda_bounds_signature(t, lo, hi),
                Type::Alias(alias) => self.lambda_bounds_signature(t, alias, alias),
                _ => self.type_signature(t, t),
            },
            _ => self.translate(t).map(|tpe| sig(field::VALUE, &[(field::FIRST, tpe)])),
        };
        self.owner = saved;
        out
    }

    /// Translates the signature of class `class`.
    fn class_signature(&mut self, class: SymbolId) -> Result<Message, Unsupported> {
        let tparams: Vec<Linked> = self.u.type_params(class).into_iter().map(Linked::Real).collect();
        let tparams = self.scope_opt(&tparams)?;
        let parents = self.u.parents(class);
        let parents = self.all(&parents)?;
        let self_type = self.class_self_type(class);
        let self_type = self.translate(self_type)?;
        let decls: Vec<Linked> = class_decls(self.u, class).into_iter().map(Linked::Real).collect();
        let decls = self.scope_opt(&decls)?;
        let mut body = Message::default();
        body.optional(field::FIRST, tparams.as_ref());
        parents.iter().for_each(|p| body.message(field::SECOND, p));
        body.optional(field::THIRD, self_type.as_ref());
        body.optional(field::DECLARATIONS, decls.as_ref());
        Ok(wrapped(field::CLASS, &body))
    }

    /// Determines the self type of class `class`: of an object's class the object's type,
    /// refined by its opaque types, else the class's self type (dotty's `ClassInfo.selfType`).
    fn class_self_type(&mut self, class: SymbolId) -> TypeId {
        if let Some(t) = opaque_self_type(self.u, class) {
            return t;
        }
        let module = self.u.source_module(class).filter(|_| self.u.is_module_class(class));
        match module {
            Some(m) if self.u.given_self_type(class).is_none() => self.u.intern_type(Type::Sym(None, m)),
            _ => self.u.self_type(class),
        }
    }

    /// Translates the signature of method type `t`: its type parameters and its parameter
    /// lists, each the parameters the document defines, else fake ones, and its result.
    fn method_signature(&mut self, mut t: TypeId) -> Result<Message, Unsupported> {
        let (mut paramss, mut tparams) = (Vec::new(), Vec::new());
        loop {
            match *self.u.ty(t) {
                Type::Method { binder, params, result, .. } => {
                    self.scopes.bind(binder, t);
                    let params = self.u.params_of(params).to_vec();
                    paramss.push(
                        params.iter().map(|&(n, tp)| self.term_param(binder, n, tp)).collect::<Vec<_>>(),
                    );
                    t = result;
                }
                Type::Poly { binder, params, result } => {
                    self.scopes.bind(binder, t);
                    let params = self.u.params_of(params).to_vec();
                    tparams.extend(params.iter().map(|&(n, tp)| self.type_param(binder, n, tp)));
                    t = result;
                }
                _ => break,
            }
        }
        let sparamss = paramss.iter().map(|p| self.scope(p)).collect::<Result<Vec<_>, _>>()?;
        let stparams = self.scope_opt(&tparams)?;
        let result = self.translate(t)?;
        let mut body = Message::default();
        body.optional(field::FIRST, stparams.as_ref());
        sparamss.iter().for_each(|p| body.message(field::SECOND, p));
        body.optional(field::THIRD, result.as_ref());
        Ok(wrapped(field::METHOD, &body))
    }

    /// Translates the signature of type bounds `lo` and `hi`: the parameters of the lambdas
    /// among them, each name once, and their results.
    fn type_signature(&mut self, lo: TypeId, hi: TypeId) -> Result<Message, Unsupported> {
        let (lo, mut params) = self.bound_params(lo);
        let (hi, hi_params) = self.bound_params(hi);
        for p in hi_params {
            let name = self.linked_display_name(p);
            if !params.iter().any(|&q| self.linked_display_name(q) == name) {
                params.push(p);
            }
        }
        self.bounds_signature(&params, lo, hi)
    }

    /// Translates the signature of type lambda `lambda` whose result has the bounds `lo` and
    /// `hi`, as dotty's bounds of two lambdas with the same parameters.
    fn lambda_bounds_signature(
        &mut self,
        lambda: TypeId,
        lo: TypeId,
        hi: TypeId,
    ) -> Result<Message, Unsupported> {
        let (_, params) = self.bound_params(lambda);
        self.bounds_signature(&params, lo, hi)
    }

    /// Encodes a type signature of type parameters `params` and bounds `lo` and `hi`.
    fn bounds_signature(
        &mut self,
        params: &[Linked],
        lo: TypeId,
        hi: TypeId,
    ) -> Result<Message, Unsupported> {
        let stparams = self.scope_opt(params)?;
        let slo = self.translate(lo)?;
        let shi = self.translate(hi)?;
        let mut body = Message::default();
        body.optional(field::FIRST, stparams.as_ref());
        body.optional(field::SECOND, slo.as_ref());
        body.optional(field::THIRD, shi.as_ref());
        Ok(wrapped(field::TYPE, &body))
    }

    /// Splits bound `t` into the result and the parameters of the type lambda it is, if any.
    fn bound_params(&mut self, t: TypeId) -> (TypeId, Vec<Linked>) {
        let Type::Lambda { binder, params, result } = *self.u.ty(t) else { return (t, Vec::new()) };
        self.scopes.bind(binder, t);
        let params = self.u.params_of(params).to_vec();
        (result, params.iter().map(|&(n, b)| self.lambda_param(binder, n, b)).collect())
    }
}

/// Encodes a signature of case `case` with the optional fields `fields`.
fn sig(case: u32, fields: &[(u32, Option<Message>)]) -> Message {
    let mut body = Message::default();
    fields.iter().for_each(|(n, m)| body.optional(*n, m.as_ref()));
    wrapped(case, &body)
}

/// Encodes a signature of case `case` with fields `body`.
fn wrapped(case: u32, body: &Message) -> Message {
    let mut out = Message::default();
    out.message(case, body);
    out
}
