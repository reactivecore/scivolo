//! Objects nobody else sees: each field is a variable of the method and the object is not created.

use super::super::for_each_local;
use super::object;
use nir::{Body, GlobalId, Inst, Local, Next, Op, Pool, PosId, Type, TypeId, Val, ValId};
use rustc_hash::{FxHashMap, FxHashSet};

/// The fields of one object that are loaded, each with the type of the load and its variable.
type Fields = Vec<(GlobalId, TypeId, ValId)>;

/// Replaces the objects of `created` of which `body` only loads and stores fields by a variable for
/// each field loaded, zero where the object was created; returns whether there was one. Kept are
/// objects that are passed, stored, returned, compared or locked, and those with a loaded field
/// that is an aggregate or `Unit`.
pub fn replace(pool: &mut Pool, created: &FxHashSet<u64>, body: &mut Body) -> bool {
    let seen = seen(pool, created, body);
    if created.iter().all(|l| seen.contains(l)) {
        return false;
    }
    let mut fields: FxHashMap<u64, Fields> = FxHashMap::default();
    let mut next = highest(body);
    for inst in &body.insts {
        let Inst::Let { id, op, .. } = inst else { continue };
        if matches!(op, Op::Classalloc { .. }) && created.contains(&id.0) && !seen.contains(&id.0) {
            fields.entry(id.0).or_default();
        }
        let Op::Fieldload { ty, obj, name } = *op else { continue };
        let Some(obj) = object(pool, created, obj).filter(|l| !seen.contains(l)) else { continue };
        let fields = fields.entry(obj).or_default();
        if fields.iter().all(|f| f.0 != name) {
            next += 1;
            let slot = TypeId(pool.types.intern(Type::Var(ty)));
            fields.push((name, ty, ValId(pool.vals.intern(Val::Local(Local(next), slot)))));
        }
    }

    let (insts, positions) = (std::mem::take(&mut body.insts), std::mem::take(&mut body.positions));
    for (inst, pos) in insts.into_iter().zip(positions) {
        match &inst {
            Inst::Let { id, op: Op::Classalloc { .. }, scope, .. } if fields.contains_key(&id.0) => {
                for &(_, ty, slot) in &fields[&id.0] {
                    let Val::Local(var, _) = *pool.val(slot) else { unreachable!("a variable") };
                    let zero = ValId(pool.vals.intern(Val::Zero(ty)));
                    next += 1;
                    emit(body, pos, (var, Op::Var(ty)), *scope);
                    emit(body, pos, (Local(next), Op::Varstore { slot, value: zero }), *scope);
                }
            }
            Inst::Let { id, op, scope, .. } => match access(pool, &fields, op) {
                Some(Access::Load(slot)) => emit(body, pos, (*id, Op::Varload(slot)), *scope),
                Some(Access::Store(slot, value)) => {
                    emit(body, pos, (*id, Op::Varstore { slot, value }), *scope)
                }
                Some(Access::Nothing) => {}
                None => push(body, inst, pos),
            },
            _ => push(body, inst, pos),
        }
    }
    true
}

/// What an operation does with a replaced object.
enum Access {
    Load(ValId),
    Store(ValId, ValId),
    /// Stores a field nobody loads, or looks up a method nobody calls.
    Nothing,
}

fn access(pool: &Pool, fields: &FxHashMap<u64, Fields>, op: &Op) -> Option<Access> {
    let of = |obj: ValId| match pool.val(obj) {
        Val::Local(l, _) => fields.get(&l.0),
        _ => None,
    };
    let slot = |fields: &Fields, name| fields.iter().find(|f| f.0 == name).map(|f| f.2);
    match *op {
        Op::Fieldload { obj, name, .. } => of(obj).and_then(|f| slot(f, name)).map(Access::Load),
        Op::Fieldstore { obj, name, value, .. } => {
            of(obj).map(|f| slot(f, name).map_or(Access::Nothing, |slot| Access::Store(slot, value)))
        }
        Op::Method { obj, .. } => of(obj).map(|_| Access::Nothing),
        _ => None,
    }
}

fn emit(body: &mut Body, pos: PosId, (id, op): (Local, Op), scope: u32) {
    push(body, Inst::Let { id, op, unwind: Next::None, scope }, pos);
}

fn push(body: &mut Body, inst: Inst, pos: PosId) {
    body.insts.push(inst);
    body.positions.push(pos);
}

/// The objects of `created` that `body` does more with than loading and storing fields of one type.
fn seen(pool: &Pool, created: &FxHashSet<u64>, body: &Body) -> FxHashSet<u64> {
    let mut read = FxHashSet::default();
    for inst in &body.insts {
        inst.for_each_operand(&mut |v| for_each_local(pool, v, &mut |l| _ = read.insert(l)));
    }

    let mut seen = FxHashSet::default();
    let mut types: FxHashMap<(u64, GlobalId), TypeId> = FxHashMap::default();
    for inst in &body.insts {
        let mut leaves = |v: ValId| for_each_local(pool, v, &mut |l| _ = seen.insert(l));
        let accessed = match inst {
            Inst::Let { op: Op::Fieldload { ty, obj, name }, .. } => Some((*obj, *name, *ty)),
            Inst::Let { op: Op::Fieldstore { ty, obj, name, value }, .. } => {
                leaves(*value);
                Some((*obj, *name, *ty))
            }
            Inst::Let { id, op: Op::Method { .. }, .. } if !read.contains(&id.0) => None,
            inst => {
                inst.for_each_operand(&mut leaves);
                None
            }
        };
        let Some((obj, name, ty)) = accessed else { continue };
        let Some(obj) = object(pool, created, obj) else { continue };
        if !is_scalar(pool, ty) || *types.entry((obj, name)).or_insert(ty) != ty {
            seen.insert(obj);
        }
    }
    seen
}

fn is_scalar(pool: &Pool, ty: TypeId) -> bool {
    !matches!(
        pool.ty(ty),
        Type::Unit | Type::Nothing | Type::StructValue(_) | Type::ArrayValue(..) | Type::Var(_)
    )
}

/// The highest number of a local or label of `body`.
fn highest(body: &Body) -> u64 {
    let mut highest = 0;
    let mut see = |l: Local| highest = highest.max(l.0);
    for inst in &body.insts {
        match inst {
            Inst::Label(l, params) => {
                see(*l);
                params.iter().for_each(|p| see(p.id));
            }
            Inst::Let { id, .. } => see(*id),
            _ => {}
        }
        if let Inst::Let { unwind: Next::Unwind(p, _), .. }
        | Inst::Throw(_, Next::Unwind(p, _))
        | Inst::Unreachable(Next::Unwind(p, _)) = inst
        {
            see(p.id);
        }
    }
    highest
}
