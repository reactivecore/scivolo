//! Method, polymorphic and type lambda types.

use super::Decoder;
use crate::NodeId;
use crate::tags::*;
use crate::types::{Type, TypeId};
use names::nme;

/// The simple name of class `scala.Nothing`.
const NOTHING: &str = "Nothing";

impl Decoder<'_> {
    /// A `POLYtype`, `METHODtype` or `TYPELAMBDAtype`: its result, then each parameter's type
    /// and name, then for a method its modifiers.
    pub fn lambda_type(&mut self, id: NodeId) -> Type {
        let (tag, k) = (self.ast.tag(id), self.ast.kids(id));
        let result = self.ty(k[0]);
        let mut params = Vec::new();
        let (mut implicit, mut contextual) = (false, false);
        let mut rest = k[1..].iter().copied();
        while let Some(c) = rest.next() {
            match self.ast.tag(c) {
                t @ (IMPLICIT | GIVEN) => (implicit, contextual) = (true, t == GIVEN),
                t if is_modifier(t) => {}
                _ => {
                    let ty = self.ty(c);
                    let name = rest.next().map_or("", |n| self.text(n));
                    let name = self.types.intern_name(name);
                    params.push((name, ty));
                }
            }
        }
        let binder = self.binder(id);
        let params = self.types.intern_params(&params);
        match tag {
            POLYtype => Type::Poly { binder, params, result },
            METHODtype => Type::Method { binder, params, result, implicit, contextual },
            _ => Type::Lambda { binder, params, result },
        }
    }

    /// A `LAMBDAtpt`: its parameters, then its body.
    pub fn lambda_tpt(&mut self, id: NodeId) -> Type {
        let k = self.ast.kids(id);
        let (params, body) = k.split_at(k.len() - 1);
        let binder = self.binder(id);
        let (params, result) = self.with_lambda_params(id, |d| {
            let params: Vec<_> = params.iter().map(|&p| (d.name(p), d.kid(p, 0))).collect();
            (params, d.ty(body[0]))
        });
        let params = self.types.intern_params(&params);
        Type::Lambda { binder, params, result }
    }

    /// Distributes type lambda `info` over the bounds it yields, as dotty forms the info of a type
    /// member such as `type F[X] <: List[X]` in a refinement: `[X] =>> (L .. H)` becomes
    /// `([X] =>> L) .. ([X] =>> H)`, a lower bound `scala.Nothing` kept (dotty's
    /// `HKTypeLambda.boundsFromParams`); another type is returned as it is.
    pub fn bounds_from_params(&mut self, info: TypeId) -> TypeId {
        let Type::Lambda { binder, params, result } = *self.types.get(info) else { return info };
        let Type::Bounds(lo, hi) = *self.types.get(result) else { return info };
        let hi = self.intern(Type::Lambda { binder, params, result: hi });
        let lo = match self.is_nothing(lo) {
            true => lo,
            false => self.intern(Type::Lambda { binder, params, result: lo }),
        };
        self.intern(Type::Bounds(lo, hi))
    }

    /// Whether decoded type `t` refers to `scala.Nothing`.
    fn is_nothing(&self, t: TypeId) -> bool {
        matches!(*self.types.get(t), Type::TypeRef(p, n)
            if self.types.name(n) == NOTHING && self.is_package(p, nme::SCALA))
    }

    /// Runs `f` with the references to the parameters of `LAMBDAtpt` `id` decoded as parameters
    /// of its binder, not by name, so that an outer parameter of the same name does not capture
    /// them.
    pub fn with_lambda_params<R>(&mut self, id: NodeId, f: impl FnOnce(&mut Self) -> R) -> R {
        let k = self.ast.kids(id);
        let binder = self.binder(id);
        let outer = self.captures.len();
        let params = &k[..k.len().saturating_sub(1)];
        let captured = params.iter().enumerate().map(|(i, &p)| (p, binder, i as u32));
        self.captures.extend(captured);
        let r = f(self);
        self.captures.truncate(outer);
        r
    }
}
