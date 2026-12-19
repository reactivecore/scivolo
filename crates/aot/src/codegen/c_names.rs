//! C names: an extern member's, and refusals of names that clash: an exported function's with
//! another export's, with an `@extern` binding's of another signature, or with the prefix of the
//! runtime's names.

use crate::R;
use crate::exports;
use crate::reach::Reach;
use cranelift_codegen::ir::Signature;
use cranelift_module::{FuncId, FuncOrDataId, Linkage, Module};
use cranelift_object::ObjectModule;
use nir::{DefnKind, GlobalId, Pool};
use rustc_hash::FxHashMap;

/// The prefix of the C names of the runtime of `scivolo-aot`, which no export may have.
const RUNTIME_PREFIX: &str = "scivolo_aot_";

/// The C name of extern member `g`; an `llvm.` intrinsic's is its C implementation's.
pub fn extern_name(pool: &Pool, g: GlobalId) -> Option<String> {
    let name = nir::demangle::extern_name(pool.member_sig(g)?)?;
    Some(match name.strip_prefix("llvm.") {
        Some(intrinsic) => format!("{RUNTIME_PREFIX}llvm_{}", intrinsic.replace('.', "_")),
        None => name,
    })
}

/// The function of C name `name` declared so far, if any.
fn declared(module: &ObjectModule, name: &str) -> Option<FuncId> {
    match module.get_name(name)? {
        FuncOrDataId::Func(id) => Some(id),
        FuncOrDataId::Data(_) => None,
    }
}

/// Names function `g`: an export by the Scala method it calls, a binding by its object.
fn name_of(reach: &mut Reach, g: GlobalId) -> R<String> {
    let defn = reach.world.defn(g).map_err(|e| e.to_string())?;
    Ok(match defn.kind {
        DefnKind::Define { .. } => exports::scala_name(&reach.world.pool, &defn),
        _ => format!("the @extern binding in {}", exports::owner_name(&reach.world.pool, g)),
    })
}

/// Names the function of `funcs` declared as `id`; the runtime of `scivolo-aot` if it is none of
/// them.
fn name_of_declared(reach: &mut Reach, funcs: &FxHashMap<GlobalId, FuncId>, id: FuncId) -> R<String> {
    match funcs.iter().find(|&(_, &f)| f == id) {
        Some((&g, _)) => name_of(reach, g),
        None => Ok("the runtime of scivolo-aot".into()),
    }
}

/// Refuses exported function `g` of C name `name` and signature `sig` (of `funcs`, the
/// functions declared so far) when `name` has the prefix of the runtime's names, is another
/// function's, or an `@extern` binding's of another signature.
pub fn check_export(
    module: &ObjectModule,
    reach: &mut Reach,
    funcs: &FxHashMap<GlobalId, FuncId>,
    g: GlobalId,
    name: &str,
    sig: &Signature,
) -> R<()> {
    if name.starts_with(RUNTIME_PREFIX) {
        let this = name_of(reach, g)?;
        return Err(format!(
            "@exported name \"{name}\" of {this}: the prefix {RUNTIME_PREFIX} is reserved for the runtime of scivolo-aot"
        ));
    }
    let Some(id) = declared(module, name) else { return Ok(()) };
    let decl = module.declarations().get_function_decl(id);
    let binding = decl.linkage == Linkage::Import;
    if binding && decl.signature == *sig {
        return Ok(());
    }
    let (this, other) = (name_of(reach, g)?, name_of_declared(reach, funcs, id)?);
    Err(match binding {
        true => format!("@exported name \"{name}\" of {this} has another signature than {other}"),
        false => format!("@exported name \"{name}\" of {this} is also defined by {other}"),
    })
}

/// Refuses `@extern` binding `g` of C name `name` and signature `sig` (of `funcs`, the functions
/// declared so far) when an exported function of that name has another signature.
pub fn check_binding(
    module: &ObjectModule,
    reach: &mut Reach,
    funcs: &FxHashMap<GlobalId, FuncId>,
    g: GlobalId,
    name: &str,
    sig: &Signature,
) -> R<()> {
    let Some(id) = declared(module, name) else { return Ok(()) };
    let decl = module.declarations().get_function_decl(id);
    if decl.linkage != Linkage::Export || decl.signature == *sig {
        return Ok(());
    }
    let other = name_of_declared(reach, funcs, id)?;
    let owner = exports::owner_name(&reach.world.pool, g);
    Err(format!("the @extern binding \"{name}\" in {owner} has another signature than @exported {other}"))
}
