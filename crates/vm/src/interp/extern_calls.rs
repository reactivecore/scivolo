//! Calls of externs through their runtime overloads, whose calls from other compilation units
//! name the extern itself with the overload's parameter types.

use super::inline::max_local;
use crate::{World, size_of};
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

/// Rewrites the calls of `defn` that pass an extern arguments of another width or kind than it
/// declares: each is converted as the extern's runtime overload converts it (`fits`). A call
/// that cannot be fitted so calls a declaration without a C function, which fails when it runs.
pub fn fit_calls(world: &mut World, defn: Rc<Defn>) -> Rc<Defn> {
    let DefnKind::Define { body, .. } = &defn.kind else { return defn };
    let mut changes = Vec::new();
    for (at, inst) in body.insts.iter().enumerate() {
        let Inst::Let { op: Op::Call { ty, ptr, .. }, .. } = inst else { continue };
        let Val::Global(g, _) = *world.pool.val(*ptr) else { continue };
        let Some(declared) = declared_type(world, g) else { continue };
        let (Type::Function(params, _), Type::Function(c_params, _)) =
            (world.pool.ty(*ty).clone(), world.pool.ty(declared).clone())
        else {
            continue;
        };
        if world.pool.is_variadic(declared) || !differ(&world.pool, &params, &c_params) {
            continue;
        }
        changes.push(match fitted(world, g, &params, &c_params) {
            Ok(convs) => Change { at, callee: g, ty: declared, convs },
            Err(e) => {
                Change { at, callee: refused(world, g, declared, defn.pos, &e), ty: *ty, convs: Vec::new() }
            }
        });
    }
    if changes.is_empty() {
        return defn;
    }
    let DefnKind::Define { ty, body } = &defn.kind else { unreachable!("matched above") };
    let body = with_changes(&mut world.pool, body, &changes);
    Rc::new(Defn { kind: DefnKind::Define { ty: *ty, body }, ..(*defn).clone() })
}

/// The rewrite of the call at instruction `at`: it calls `callee` with type `ty`, its arguments
/// converted by `convs`.
struct Change {
    at: usize,
    callee: GlobalId,
    ty: TypeId,
    convs: Vec<ArgConv>,
}

/// Argument `arg` converted by `conv` to C parameter type `ty`.
struct ArgConv {
    arg: usize,
    conv: Conv,
    ty: TypeId,
}

/// The type of extern `g`, if `g` is an extern function.
fn declared_type(world: &mut World, g: GlobalId) -> Option<TypeId> {
    world.pool.member_sig(g).and_then(nir::demangle::extern_name)?;
    match world.defn(g).ok()?.kind {
        DefnKind::Declare { ty } => Some(ty),
        _ => None,
    }
}

/// Whether a value of each of `params` is passed otherwise than one of `c_params`: another
/// count, width or kind.
fn differ(pool: &Pool, params: &[TypeId], c_params: &[TypeId]) -> bool {
    params.len() != c_params.len()
        || params.iter().zip(c_params).any(|(&p, &c)| machine(pool, p) != machine(pool, c))
}

/// The width of a value of type `t` and whether it is a floating-point number.
fn machine(pool: &Pool, t: TypeId) -> (u32, bool) {
    (size_of(pool, t), matches!(pool.ty(t), Type::Float | Type::Double))
}

/// The conversions that fit the arguments of a call of extern `g` with `params` to `c_params`;
/// refuses an argument its runtime overload does not fit by an extension to a wider or a
/// truncation to a narrower integer.
fn fitted(
    world: &mut World,
    g: GlobalId,
    params: &[TypeId],
    c_params: &[TypeId],
) -> Result<Vec<ArgConv>, String> {
    let fits = fits(world, g, params)?;
    let pool = &world.pool;
    let mut convs = Vec::new();
    for (i, ((&p, &c), fit)) in params.iter().zip(c_params).zip(fits).enumerate() {
        let ((from, float_p), (to, float_c)) = (machine(pool, p), machine(pool, c));
        if (from, float_p) == (to, float_c) {
            continue;
        }
        let conv = match fit {
            Some(Fit::Zext) if !float_p && !float_c && from < to => Conv::Zext,
            Some(Fit::Sext) if !float_p && !float_c && from < to => Conv::Sext,
            Some(Fit::Trunc) if !float_p && !float_c && from > to => Conv::Trunc,
            _ => {
                let name = world.name(g);
                return Err(format!("{name} takes {:?}, the call passes {:?}", pool.ty(c), pool.ty(p)));
            }
        };
        convs.push(ArgConv { arg: i, conv, ty: c });
    }
    Ok(convs)
}

/// A declaration of type `ty` at `pos` beside extern `g`, without a C function, whose call
/// fails with `reason`.
fn refused(world: &mut World, g: GlobalId, ty: TypeId, pos: nir::PosId, reason: &str) -> GlobalId {
    let owner = world.owner(g);
    let r = world.member(owner, &format!("({reason})"));
    world.define(Defn { name: r, attrs: Vec::new(), pos, kind: DefnKind::Declare { ty } });
    r
}

/// `body` with `changes` applied, each conversion a new local before its call.
fn with_changes(pool: &mut Pool, body: &nir::Body, changes: &[Change]) -> nir::Body {
    let mut fresh = max_local(body) + 1;
    let mut out = nir::Body { insts: Vec::new(), positions: Vec::new(), ..body.clone() };
    for (at, (inst, &pos)) in body.insts.iter().zip(&body.positions).enumerate() {
        let mut inst = inst.clone();
        let (Some(change), Inst::Let { op: Op::Call { ty, ptr, args }, scope, .. }) =
            (changes.iter().find(|c| c.at == at), &mut inst)
        else {
            out.insts.push(inst);
            out.positions.push(pos);
            continue;
        };
        for c in &change.convs {
            let id = Local(fresh);
            fresh += 1;
            let op = Op::Conv { conv: c.conv, ty: c.ty, value: args[c.arg] };
            out.insts.push(Inst::Let { id, op, unwind: Next::None, scope: *scope });
            out.positions.push(pos);
            args[c.arg] = ValId(pool.vals.intern(Val::Local(id, c.ty)));
        }
        *ty = change.ty;
        *ptr = ValId(pool.vals.intern(Val::Global(change.callee, change.ty)));
        out.insts.push(inst);
        out.positions.push(pos);
    }
    out
}
