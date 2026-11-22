// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala

use super::super::Universe;
use super::class::Owners;
use super::inner;
use super::signatures::{Sig, bounded_by_object, bounds};
use crate::types::{NameId, Type, TypeId};
use classfile::{ACC_VARARGS, MemberInfo};
use names::nme;

/// The type of method `m` of signature `text`: polymorphic in its type parameters, a
/// constructor in the class's instead, returning the class's type (dotty's
/// `normalizeConstructorInfo`), an inner class's without the outer instance its descriptor
/// starts with (`normalizeConstructorParams`); its parameters named by position as its source or
/// `MethodParameters` attribute gives them, else `x$0`, `x$1`, …; a constructor with type
/// parameters of its own is refused.
pub fn method_type(u: &mut Universe, owners: &Owners, m: &MemberInfo, text: &str) -> Result<TypeId, String> {
    let mut sig = Sig::new(text);
    let own = sig.type_params(u)?;
    let constructor = m.name == nme::CONSTRUCTOR;
    if constructor && !own.is_empty() {
        return Err(format!("constructor of signature `{text}` with type parameters of its own"));
    }
    let mut params: Vec<(String, &str)> = if constructor { owners.params.clone() } else { Vec::new() };
    params.extend(own.iter().map(|(n, b)| (n.clone(), *b)));
    let binder = u.fresh_binder();
    let mut vars = owners.vars[..if constructor { owners.outer } else { owners.vars.len() }].to_vec();
    for (i, (name, b)) in params.iter().enumerate() {
        let param = u.types.intern(Type::Param(binder, i as u32));
        vars.push((name.clone(), param, bounded_by_object(b)));
    }
    let bounds: Vec<(NameId, TypeId)> = params
        .iter()
        .map(|(n, b)| Ok((u.types.intern_name(n), bounds(u, b, &vars)?)))
        .collect::<Result<_, String>>()?;
    let (mut param_types, mut result) = sig.method(u, &vars, m.access & ACC_VARARGS != 0)?;
    let inner = inner::is_inner(u, owners.class);
    if constructor && m.signature.is_none() && inner && !param_types.is_empty() {
        param_types.remove(0);
    }
    if constructor {
        let class = inner::class_type(u, owners.class);
        let own = &vars[owners.outer..owners.outer + owners.params.len()];
        let args: Vec<TypeId> = own.iter().map(|&(_, t, _)| t).collect();
        result = if args.is_empty() { class } else { u.types.intern_applied(class, &args) };
    }
    let names: Vec<_> = param_types
        .into_iter()
        .enumerate()
        .map(|(i, t)| match m.param_names.get(i) {
            Some(Some(name)) => (u.types.intern_name(name), t),
            _ => (u.types.intern_name(&format!("x${i}")), t),
        })
        .collect();
    let mbinder = u.fresh_binder();
    let method = u.types.intern_method(mbinder, &names, result, false, false);
    Ok(match bounds.is_empty() {
        true => method,
        false => u.types.intern_poly(binder, &bounds, method),
    })
}
