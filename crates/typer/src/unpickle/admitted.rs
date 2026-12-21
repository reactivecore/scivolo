//! The types a read tree may have: none the decoder could not decode or resolve.

use super::{Refusal, Unpickler};
use crate::tpd::TNodeId;
use names::nme;
use tasty::{NameId, Type, TypeId, Universe};

impl Unpickler<'_> {
    /// Refuses tree `t` if its type is not admitted.
    pub fn check_type(&mut self, t: TNodeId) -> Result<(), Refusal> {
        match self.tpd.get(t).tpe {
            Some(tpe) => self.check(tpe),
            None => Ok(()),
        }
    }

    /// Refuses type `t` if it is not admitted.
    pub fn check(&mut self, t: TypeId) -> Result<(), Refusal> {
        refusal(self.u, t, &[]).map_or(Ok(()), Err)
    }
}

/// Why type `t` is not admitted, the parameters of the type lambdas around it named by `bound`.
fn refusal(u: &mut Universe, t: TypeId, bound: &[(tasty::FileId, NameId)]) -> Option<Refusal> {
    let mut found = None;
    u.map_type(t, &mut |u, part| {
        let ty = *u.ty(part);
        let refused = match ty {
            Type::Lambda { binder, params, result } => {
                let mut inner = bound.to_vec();
                inner.extend(u.params_of(params).iter().map(|&(n, _)| (binder.0, n)));
                let in_params = (0..u.params_of(params).len()).find_map(|i| {
                    let p = u.params_of(params)[i].1;
                    refusal(u, p, &inner)
                });
                found = found.or(in_params).or_else(|| refusal(u, result, &inner));
                return Some(part);
            }
            Type::Local(b, n) if bound.iter().any(|(f, m)| *f == b.0 && *m == n) => None,
            Type::PackageName(n) if u.package_or_jdk(n).is_some() => None,
            Type::Other(_) | Type::Local(..) | Type::PackageName(_) => Some("undecoded type read from TASTy"),
            Type::TypeRef(p, n) | Type::TermRef(p, n) => {
                let is_type = u.type_ref(part).is_some();
                match u.resolve(p, n, is_type) {
                    Some(_) => None,
                    None if is_type && u.refinement_named(p, n).is_some() => None,
                    None if !is_type && u.term_refinement_named(p, n).is_some() => None,
                    None if u.param_ref(p).is_some() => None,
                    None if !is_type && u.name(n) == nme::APPLY && u.poly_function_apply_of(p).is_some() => {
                        None
                    }
                    None if is_type && class_type_param(u, p, n) => None,
                    None => Some("unresolved reference read from TASTy"),
                }
            }
            _ => None,
        };
        found = found.or(refused);
        None
    });
    found
}

/// Whether `p.n` names a type parameter of the class of `p`, as dotty's capture conversion
/// writes the argument of `t: C[?]` (`t.T`); of an intersection, the class of an operand.
fn class_type_param(u: &mut Universe, p: TypeId, n: NameId) -> bool {
    let widened = u.widen(p);
    let name = u.name(n).to_owned();
    u.operands(widened, false).into_iter().any(|t| {
        let params = u.class_symbol(t).map(|c| u.type_params(c)).unwrap_or_default();
        params.iter().any(|&tp| u.symbol(tp).name == name)
    })
}
