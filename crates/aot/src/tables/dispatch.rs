//! The call tables of a class's metadata: its vtable and the table of its interface methods and
//! reflective proxies by key, which generated calls read.

use super::rtti::side_table;
use crate::R;
use crate::blob::Blob;
use crate::classes::{ClassId, method_key};
use crate::codegen::Decls;
use crate::reach::Reach;
use cranelift_module::FuncId;
use cranelift_object::ObjectModule;
use nir::StrId;

/// Fills the vtable and the interface method table of class `cls` into its metadata `blob`.
pub fn define(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    cls: ClassId,
    blob: &mut Blob,
) -> R<()> {
    let (itable, itable_len, vtable) = (decls.rtti.itable, decls.rtti.itable_len, decls.rtti.vtable);
    if !reach.is_allocated(cls) {
        return Ok(());
    }
    let slots = reach.classes.get(cls).slots.clone();
    for (i, sig) in slots.into_iter().enumerate() {
        let called = reach.vcalls.contains(&sig);
        match target(module, reach, decls, cls, sig, true)? {
            Some(f) => blob.funcs.push((vtable as usize + 8 * i, f)),
            None if called => {
                let (class, method) =
                    (reach.world.name(reach.classes.get(cls).name), reach.world.pool.str(sig));
                return Err(format!("{class} has no implementation of {method}"));
            }
            None => {}
        }
    }
    let mut entries = Vec::new();
    for sig in reach.icalls.iter().chain(&reach.dyncalls).copied().collect::<Vec<StrId>>() {
        if let Some(f) = target(module, reach, decls, cls, sig, false)? {
            entries.push((method_key(reach.world.pool.str(sig)), sig, f));
        }
    }
    entries.sort_by_key(|e| e.0);
    if let Some(w) = entries.windows(2).find(|w| w[0].0 == w[1].0) {
        let pool = &reach.world.pool;
        return Err(format!("itable keys of {} and {} collide", pool.str(w[0].1), pool.str(w[1].1)));
    }
    let mut table = Blob { bytes: vec![0; 16 * entries.len().max(1)], ..Blob::default() };
    for (i, (key, _, f)) in entries.iter().enumerate() {
        table.bytes[16 * i..16 * i + 8].copy_from_slice(&key.to_le_bytes());
        table.funcs.push((16 * i + 8, *f));
    }
    let at = itable_len as usize;
    blob.bytes[at..at + 8].copy_from_slice(&(entries.len() as u64).to_le_bytes());
    blob.data.push((itable as usize, side_table(module, reach, cls, "itable", table)?));
    Ok(())
}

/// The implementation of `sig` in `cls`, if it is called through a vtable (`virtual`) or an
/// itable and `cls` has one; for a proxy signature, the proxy.
fn target(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    cls: ClassId,
    sig: StrId,
    virtual_: bool,
) -> R<Option<FuncId>> {
    let called = match virtual_ {
        true => reach.vcalls.contains(&sig),
        false => reach.icalls.contains(&sig) || reach.dyncalls.contains(&sig),
    };
    if !called {
        return Ok(None);
    }
    match reach.target(cls, sig)? {
        Some(g) => decls.func(module, reach, g).map(Some),
        None => Ok(None),
    }
}
