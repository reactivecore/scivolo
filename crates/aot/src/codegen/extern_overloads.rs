//! The integer conversions of the runtime overloads of extern methods, whose calls from other
//! compilation units name the extern itself.

use crate::R;
use nir::{Conv, DefnKind, GlobalId, Inst, Op, Type, TypeId, Val};
use vm::World;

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
/// zero-extended). None for an argument the overload converts otherwise or not at all.
/// Refuses a call of an extern without such an overload.
pub fn fits(world: &mut World, g: GlobalId, params: &[TypeId]) -> R<Vec<Option<Fit>>> {
    let pool = &world.pool;
    let owner = world.owner(g);
    let name = pool.member_sig(g).and_then(nir::demangle::extern_name).ok_or("an extern without a name")?;
    let refusal = || format!("{name}: a call with other parameter types than the C function and no overload");

    for m in world.members(owner).map_err(|e| e.to_string())?.to_vec() {
        if world.pool.member_sig(m).and_then(vm::method_name) != Some(name.as_str()) {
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
    Err(refusal())
}

/// The fit of the first integer conversion in `insts` of local `l`.
fn conversion(pool: &nir::Pool, insts: &[Inst], l: nir::Local) -> Option<Fit> {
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
