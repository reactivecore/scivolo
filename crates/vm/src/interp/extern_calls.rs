//! Calls of externs through their runtime overloads, whose calls from other compilation units
//! name the extern itself with the overload's parameter types.

use crate::World;
use nir::{Conv, Defn, DefnKind, GlobalId, Inst, Local, Next, Op, Pool, Type, TypeId, Val, ValId};
use std::rc::Rc;

/// How an integer argument is fitted to a C parameter of another width.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit {
    Zext,
    Sext,
    Trunc,
}

/// Determines how each argument of a call of extern `g` with parameter types `params` is fitted
/// to the C function, as the runtime overload of `g` with these parameter types converts it.
///
/// Scala Native compiles `stdlib.malloc(64)`, a call of the overload
/// `def malloc(size: Int): Ptr[Byte] = malloc(size.toCSize)` of the extern
/// `def malloc(size: CSize): Ptr[Byte] = extern`, as a call of the extern with an `Int`; the
/// argument is fitted by the conversion the overload applies to its parameter (`toCSize`:
/// zero-extended, `toSize`: sign-extended). None for an argument the overload converts
/// otherwise or not at all. Refuses a call of an extern without such an overload.
pub fn fits(world: &mut World, g: GlobalId, params: &[TypeId]) -> Result<Vec<Option<Fit>>, String> {
    let owner = world.owner(g);
    let name =
        world.pool.member_sig(g).and_then(nir::demangle::extern_name).ok_or("an extern without a name")?;

    for m in world.members(owner).map_err(|e| e.to_string())?.to_vec() {
        if world.pool.member_sig(m).and_then(crate::method_name) != Some(name.as_str()) {
            continue;
        }
        let defn = world.defn(m).map_err(|e| e.to_string())?;
        let DefnKind::Define { ty, body } = &defn.kind else { continue };
        let Type::Function(own, _) = world.pool.ty(*ty) else { continue };
        let Some(Inst::Label(_, block_params)) = body.insts.first() else { continue };
        if !own.ends_with(params) || own.len() > params.len() + 1 || block_params.len() < params.len() {
            continue;
        }
        let locals = &block_params[block_params.len() - params.len()..];
        return Ok(locals.iter().map(|p| conversion(&world.pool, &body.insts, p.id)).collect());
    }
    Err(format!("{name}: a call with other parameter types than the C function and no overload"))
}

/// The fit of the first integer conversion in `insts` of local `l`.
fn conversion(pool: &Pool, insts: &[Inst], l: Local) -> Option<Fit> {
    insts.iter().find_map(|i| match i {
        Inst::Let { op: Op::Conv { conv, value, .. }, .. } if matches!(pool.val(*value), Val::Local(v, _) if *v == l) => {
            match conv {
                Conv::Zext | Conv::ZSizeCast => Some(Fit::Zext),
                Conv::Sext | Conv::SSizeCast => Some(Fit::Sext),
                Conv::Trunc => Some(Fit::Trunc),
                _ => None,
            }
        }
        _ => None,
    })
}

/// Rewrites the calls of `defn` that pass an extern integers of other types than it declares:
/// each such argument is first converted as the extern's runtime overload converts it
/// (`fits`). Leaves other calls, and calls of an extern without such an overload, unchanged.
pub fn fit_calls(world: &mut World, defn: Rc<Defn>) -> Rc<Defn> {
    let DefnKind::Define { body, .. } = &defn.kind else { return defn };
    let mut conversions = Vec::new();
    for (at, inst) in body.insts.iter().enumerate() {
        let Inst::Let { op: Op::Call { ty, ptr, args }, scope, .. } = inst else { continue };
        let Val::Global(g, _) = *world.pool.val(*ptr) else { continue };
        let Some(declared) = declared_params(world, g) else { continue };
        let Type::Function(params, _) = world.pool.ty(*ty).clone() else { continue };
        if params == declared || params.len() != declared.len() {
            continue;
        }
        let Ok(fits) = fits(world, g, &params) else { continue };
        for (i, fit) in fits.into_iter().enumerate() {
            let conv = match fit {
                Some(Fit::Zext) => Conv::Zext,
                Some(Fit::Sext) => Conv::Sext,
                Some(Fit::Trunc) => Conv::Trunc,
                None => continue,
            };
            if params[i] != declared[i] {
                conversions.push(Converted {
                    at,
                    arg: i,
                    value: args[i],
                    conv,
                    ty: declared[i],
                    scope: *scope,
                });
            }
        }
    }
    if conversions.is_empty() {
        return defn;
    }
    let body = with_conversions(&mut world.pool, body, &conversions);
    let kind = match &defn.kind {
        DefnKind::Define { ty, .. } => DefnKind::Define { ty: *ty, body },
        _ => unreachable!("matched above"),
    };
    Rc::new(Defn { kind, ..(*defn).clone() })
}

/// An argument `arg` of the call at instruction `at`, converted by `conv` to type `ty`.
struct Converted {
    at: usize,
    arg: usize,
    value: ValId,
    conv: Conv,
    ty: TypeId,
    scope: u32,
}

/// The parameter types extern `g` declares, if `g` is an extern function.
fn declared_params(world: &mut World, g: GlobalId) -> Option<Vec<TypeId>> {
    world.pool.member_sig(g).and_then(nir::demangle::extern_name)?;
    let defn = world.defn(g).ok()?;
    let DefnKind::Declare { ty } = defn.kind else { return None };
    match world.pool.ty(ty) {
        Type::Function(params, _) => Some(params.clone()),
        _ => None,
    }
}

/// `body` with each of `conversions` as a new local before its call, which passes that local.
fn with_conversions(pool: &mut Pool, body: &nir::Body, conversions: &[Converted]) -> nir::Body {
    let mut fresh = max_local(body) + 1;
    let mut out = nir::Body { insts: Vec::new(), positions: Vec::new(), ..body.clone() };
    for (at, (inst, &pos)) in body.insts.iter().zip(&body.positions).enumerate() {
        let mut inst = inst.clone();
        for c in conversions.iter().filter(|c| c.at == at) {
            let id = Local(fresh);
            fresh += 1;
            let op = Op::Conv { conv: c.conv, ty: c.ty, value: c.value };
            out.insts.push(Inst::Let { id, op, unwind: Next::None, scope: c.scope });
            out.positions.push(pos);
            if let Inst::Let { op: Op::Call { args, .. }, .. } = &mut inst {
                args[c.arg] = ValId(pool.vals.intern(Val::Local(id, c.ty)));
            }
        }
        out.insts.push(inst);
        out.positions.push(pos);
    }
    out
}

/// The highest local `body` defines.
fn max_local(body: &nir::Body) -> u64 {
    let ids = body.insts.iter().flat_map(|i| match i {
        Inst::Label(l, params) => std::iter::once(l.0).chain(params.iter().map(|p| p.id.0)).collect(),
        Inst::Let { id, unwind: Next::Unwind(p, _), .. } => vec![id.0, p.id.0],
        Inst::Let { id, .. } => vec![id.0],
        _ => Vec::new(),
    });
    ids.max().unwrap_or(0)
}
