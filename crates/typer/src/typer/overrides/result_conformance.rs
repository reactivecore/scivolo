// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Whether an overriding member's result type conforms to the overridden one's (dotty's
//! `Type.overrides` of `checkOverride`, with its `upwardsSelf` retry).

use super::super::Typer;
use super::clauses::{clause, clause_overrides, own_params_info, param_skolems, params_as_skolems};
use crate::symbols::Completion;
use tasty::{Binder, Kind, SymbolId, Type, TypeId, Universe};

/// Whether the result type of member `d` conforms to that of member `m`, both seen from the
/// class of `site`'s `this` or else from `site`, with `m`'s type and value parameters renamed to
/// `d`'s.
pub fn result_conforms(t: &mut Typer<'_>, site: TypeId, d: SymbolId, m: SymbolId) -> bool {
    let this = t.u.intern_type(Type::This(site));
    results_conform(t, (site, this), d, m) || results_conform(t, (site, site), d, m)
}

/// Whether the result type of member `d` conforms to that of member `m`, both seen from `prefix`
/// in the class of `site`, else with references to `d`'s term parameters as paths of their types,
/// else with abstract types replaced by the aliases overriding them and a
/// type parameter result by its bound; false if a clause of `d` may not override `m`'s.
fn results_conform(t: &mut Typer<'_>, (site, prefix): (TypeId, TypeId), d: SymbolId, m: SymbolId) -> bool {
    let (mut rd, mut rm) = (own_params_info(t, prefix, d), own_params_info(t, prefix, m));
    let (mut bounds, mut own_clauses, mut type_clauses) = (Vec::new(), Vec::new(), Vec::new());
    loop {
        match (clause(t, rd), clause(t, rm)) {
            (Some(a), Some(b)) if a.is_type == b.is_type && a.params.len() == b.params.len() => {
                if !clause_overrides(t, &a, &b) {
                    return false;
                }
                let rb = t.u.param_syms_as_refs(b.result, &b.params, b.binder);
                rm = t.u.with_binder(rb, (b.binder, &b.params), a.binder);
                rd = t.u.param_syms_as_refs(a.result, &a.params, a.binder);
                if !a.is_type {
                    own_clauses.push((a.binder, a.params.clone()));
                }
                if a.is_type {
                    type_clauses.push((a.binder, a.params.len()));
                    for (i, &(_, info)) in a.params.iter().enumerate() {
                        bounds.push((t.u.intern_type(Type::Param(a.binder, i as u32)), info));
                    }
                }
            }
            (Some(a), _) if !a.is_type && a.params.is_empty() => rd = a.result,
            (_, Some(b)) if !b.is_type && b.params.is_empty() => rm = b.result,
            _ => break,
        }
    }

    let (rd, rm) = (widen_expr(t, rd), widen_expr(t, rm));
    let (rd, rm) = (strip_annotations(t.u, rd), strip_annotations(t.u, rm));
    let (rd, rm) = (param_paths_named(t.u, rd), param_paths_named(t.u, rm));
    if conforms_overridden(t, site, rd, rm) {
        return true;
    }
    let skolems = param_skolems(t, &own_clauses);
    let (kd, km) = (params_as_skolems(t, rd, &skolems), params_as_skolems(t, rm, &skolems));
    if (kd, km) != (rd, rm) && conforms_overridden(t, site, kd, km) {
        return true;
    }
    let (sd, sm) = (own_type_params(t, d, &type_clauses, rd), own_type_params(t, d, &type_clauses, rm));
    if (sd, sm) != (rd, rm) && conforms_overridden(t, site, sd, sm) {
        return true;
    }
    let mut rd = rd;
    for _ in own_clauses.iter().flat_map(|(_, params)| params) {
        let Some(info) = t.u.singleton_param_info(rd, &own_clauses) else { break };
        rd = info;
        if conforms_overridden(t, site, rd, rm) {
            return true;
        }
    }
    let overridden = |t: &mut Typer<'_>, ty: TypeId| t.u.map_type(ty, &mut |u, x| u.overriding_member(x));
    let (rd, rm) = (overridden(t, rd), overridden(t, rm));
    let bound = |t: &Typer<'_>, ty: TypeId, upper: bool| {
        let info = bounds.iter().find(|&&(p, _)| p == ty).map(|&(_, info)| info);
        info.and_then(|i| t.u.bounds(i)).map_or(ty, |(lo, hi)| if upper { hi } else { lo })
    };
    let (rd, rm) = (bound(t, rd, true), bound(t, rm, false));
    if t.conforms(rd, rm) {
        return true;
    }
    complete_selecting_object(t, rd);
    complete_base_classes(t, rd);
    t.conforms(rd, rm)
}

/// Completes the object and object class that `ty`, or the type constructor it applies, is selected
/// on, as `O` of `O.C[T]`, which may hold the class it refers to.
fn complete_selecting_object(t: &mut Typer<'_>, ty: TypeId) {
    let tycon = t.u.applied(ty).map_or(ty, |(c, _)| c);
    let Some((prefix, _)) = t.u.type_ref(tycon) else { return };
    if let Some(object) = t.u.resolve_ref(prefix) {
        t.complete(object);
    }
    let widened = t.u.widen(prefix);
    if let Some(class) = t.u.class_symbol(widened) {
        t.complete(class);
    }
}

/// Completes the class of `ty` and, through their parents, its base classes.
fn complete_base_classes(t: &mut Typer<'_>, ty: TypeId) {
    let (mut seen, mut todo) = (Vec::new(), t.u.class_symbol(ty).into_iter().collect::<Vec<_>>());
    while let Some(c) = todo.pop() {
        if !seen.contains(&c) {
            seen.push(c);
            t.complete(c);
            let parents = t.u.parents(c);
            todo.extend(parents.into_iter().filter_map(|p| t.u.class_symbol(p)));
        }
    }
}

/// Whether `a` conforms to `b`, else with the abstract types they refer to replaced by the aliases
/// overriding them in the class of `site`.
pub fn conforms_overridden(t: &mut Typer<'_>, site: TypeId, a: TypeId, b: TypeId) -> bool {
    if t.conforms(a, b) {
        return true;
    }
    complete_overriders(t, site, &[a, b]);
    t.complete_refined_members(a, b);
    if t.conforms(a, b) {
        return true;
    }
    let overridden = |t: &mut Typer<'_>, ty: TypeId| t.u.map_type(ty, &mut |u, x| u.overriding_member(x));
    let (a, b) = (overridden(t, a), overridden(t, b));
    t.conforms(a, b)
}

/// `ty` without its annotations, as capture sets.
fn strip_annotations(u: &mut Universe, ty: TypeId) -> TypeId {
    u.map_type(ty, &mut |u, x| match *u.ty(x) {
        Type::Annotated(inner, _) => Some(strip_annotations(u, inner)),
        _ => None,
    })
}

/// `ty` with each type member selected on a path from a method parameter selected by name, as a
/// result read from TASTy refers to it, as `copied.ThisTree` of `(copied: Tree): copied.ThisTree`.
fn param_paths_named(u: &mut Universe, ty: TypeId) -> TypeId {
    u.map_type(ty, &mut |u, x| {
        let Type::Sym(Some(p), s) = *u.ty(x) else { return None };
        let mut root = p;
        while let Type::Sym(Some(q), _) | Type::TermRef(q, _) | Type::TypeRef(q, _) = *u.ty(root) {
            root = q;
        }
        if u.symbol(s).kind != Kind::Type || u.param_ref(root).is_none() {
            return None;
        }
        let p = param_paths_named(u, p);
        let name = u.interned_name(s);
        Some(u.intern_type(Type::TypeRef(p, name)))
    })
}

/// Completes the type members of the unit in the base classes of `site`'s class and of the
/// classes of the prefixes on which `types` refer to abstract types, named as those types.
fn complete_overriders(t: &mut Typer<'_>, site: TypeId, types: &[TypeId]) {
    let (mut names, mut prefixes) = (Vec::new(), vec![site]);
    for &ty in types {
        t.u.map_type(ty, &mut |u, x| {
            if let Type::Sym(Some(p), s) = *u.ty(x)
                && u.symbol(s).kind == Kind::Type
            {
                names.push(u.symbol(s).name.clone());
                prefixes.push(match *u.ty(p) {
                    Type::This(c) => c,
                    _ => p,
                });
            }
            None
        });
    }
    let classes: Vec<SymbolId> = prefixes.into_iter().filter_map(|p| t.u.class_symbol(p)).collect();
    for cls in classes {
        complete_named_types(t, cls, &names);
    }
}

/// Completes the pending type members named `names` of the unit in the base classes of `cls`.
fn complete_named_types(t: &mut Typer<'_>, cls: SymbolId, names: &[String]) {
    for b in t.u.linearization(cls) {
        let decls = t.u.symbol(b).decls.clone();
        for d in decls {
            let pending = matches!(t.syms.completions.get(&d), Some(Completion::Pending { .. }));
            if pending && t.u.symbol(d).kind == Kind::Type && names.contains(&t.u.symbol(d).name) {
                t.complete(d);
            }
        }
    }
}

/// `ty` with its references to the parameters of type clauses `clauses` (binder, size), in order,
/// made references to the type parameters of `d`, whose bounds the comparison then knows, as
/// `V <: V1` for `[V1 >: V]`.
fn own_type_params(t: &mut Typer<'_>, d: SymbolId, clauses: &[(Binder, usize)], ty: TypeId) -> TypeId {
    let own = t.u.type_params(d);
    t.u.map_type(ty, &mut |u, x| {
        let Type::Param(binder, i) = *u.ty(x) else { return None };
        let mut offset = 0;
        for &(b, n) in clauses {
            if b == binder {
                let s = *own.get(offset + i as usize)?;
                return Some(u.intern_type(Type::Sym(None, s)));
            }
            offset += n;
        }
        None
    })
}

/// `T` for `=> T`, else `ty`.
fn widen_expr(t: &Typer<'_>, ty: TypeId) -> TypeId {
    match *t.u.ty(ty) {
        Type::ByName(r) => r,
        _ => ty,
    }
}
