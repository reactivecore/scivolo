//! Conformance of the types of an overriding and an overridden member, with the abstract types they
//! refer to completed and replaced by the aliases overriding them.

use super::super::Typer;
use crate::symbols::Completion;
use tasty::{Kind, SymbolId, Type, TypeId};

/// Whether `a` conforms to `b`, else with the abstract types they refer to replaced by the aliases
/// overriding them in the class of `site`.
pub fn conforms_overridden(t: &mut Typer<'_>, site: TypeId, a: TypeId, b: TypeId) -> bool {
    if conforms_after_typer(t, a, b) {
        return true;
    }
    complete_overriders(t, site, &[a, b]);
    t.complete_refined_members(a, b);
    if conforms_after_typer(t, a, b) {
        return true;
    }
    let overridden = |t: &mut Typer<'_>, ty: TypeId| t.u.map_type(ty, &mut |u, x| u.overriding_member(x));
    let (a, b) = (overridden(t, a), overridden(t, b));
    conforms_after_typer(t, a, b)
}

/// Tells whether `a` conforms to `b` with the wildcards of type arguments captured, as dotty
/// compares after the typer.
pub fn conforms_after_typer(t: &mut Typer<'_>, a: TypeId, b: TypeId) -> bool {
    let outer = t.u.set_captures_wildcards(true);
    let conforms = t.conforms(a, b);
    t.u.set_captures_wildcards(outer);
    conforms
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
