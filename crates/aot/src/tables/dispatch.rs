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
use rustc_hash::{FxHashMap, FxHashSet};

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

/// Fails if the itable key of a structural call's proxy signature equals the key of another
/// called interface method or proxy signature (Scala Native's `Metadata.checkDynsigKeys`).
pub fn check_keys(reach: &Reach) -> R<()> {
    let pool = &reach.world.pool;
    let keyed = |sigs: &FxHashSet<StrId>| -> Vec<(u64, &str)> {
        sigs.iter().map(|&s| (method_key(pool.str(s)), pool.str(s))).collect()
    };
    match collision(&keyed(&reach.dyncalls), &keyed(&reach.icalls)) {
        Some([a, b]) => Err(format!("itable keys of {a} and {b} collide")),
        None => Ok(()),
    }
}

/// Finds two signatures with one key, the first of `dynsigs`, the second of `dynsigs` or
/// `others`; each given with its key.
fn collision<'s>(dynsigs: &[(u64, &'s str)], others: &[(u64, &'s str)]) -> Option<[&'s str; 2]> {
    let mut by_key = FxHashMap::default();
    for &(key, sig) in dynsigs {
        if let Some(seen) = by_key.insert(key, sig).filter(|&seen| seen != sig) {
            return Some([seen, sig]);
        }
    }
    let other = others.iter().find(|(key, sig)| by_key.get(key).is_some_and(|d| d != sig))?;
    Some([by_key[&other.0], other.1])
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
    match reach.dispatched_target(cls, sig)? {
        Some(g) => decls.func(module, reach, g).map(Some),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::collision;

    #[test]
    fn a_proxy_key_may_not_be_that_of_another_proxy_or_interface_method() {
        let dynsigs = [(1, "P3fooE"), (2, "P3barE")];
        assert_eq!(collision(&dynsigs, &[(3, "D3bazO")]), None);
        assert_eq!(collision(&dynsigs, &[(2, "D3bazO")]), Some(["P3barE", "D3bazO"]));
        assert_eq!(collision(&[(1, "P3fooE"), (1, "P3barE")], &[]), Some(["P3fooE", "P3barE"]));
    }
}
