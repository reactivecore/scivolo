//! Method, polymorphic and type lambda types.

use super::Decoder;
use crate::NodeId;
use crate::tags::*;
use crate::types::Type;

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
