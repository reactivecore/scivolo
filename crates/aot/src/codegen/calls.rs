//! Calls: direct, through a method pointer and variadic.

use super::body::FnBuilder;
use super::c_unwind;
use super::stops::unsupported_feature;
use crate::R;
use cranelift_codegen::ir::{InstBuilder, Value};
use nir::{Type, TypeId, Val, ValId};

impl FnBuilder<'_, '_> {
    /// A call into local `id`: its result, or none when it is an aggregate, whose fields `id` then
    /// holds.
    pub fn call(&mut self, id: u64, ty: TypeId, ptr: ValId, args: &[ValId]) -> R<Option<Value>> {
        let Type::Function(_, ret) = *self.reach.world.pool.ty(ty) else {
            return Err("a call of a non-function type".into());
        };
        let results = self.call_results(ty, ptr, args)?;
        if self.is_aggregate(ret) {
            self.pairs.insert(id, results);
            return Ok(None);
        }
        Ok(results.first().copied())
    }

    /// The results of a call of `ptr` with `args`, the fields of an aggregate one each.
    fn call_results(&mut self, ty: TypeId, ptr: ValId, args: &[ValId]) -> R<Vec<Value>> {
        if self.reach.world.pool.is_variadic(ty) {
            let Val::Global(g, _) = *self.reach.world.pool.val(ptr) else {
                return Err("a variadic call through a pointer".into());
            };
            return Ok(self.variadic_call(g, ty, args)?.into_iter().collect());
        }
        let pool = &self.reach.world.pool;
        let callee = match pool.val(ptr) {
            Val::Global(g, _) => pool.mangle(*g),
            v => format!("{v:?}"),
        };
        let sig = self.decls.signature(pool, ty).map_err(|e| format!("{e} (call of {callee})"))?;
        let Type::Function(params, _) = self.reach.world.pool.ty(ty).clone() else {
            return Err("a call of a non-function type".into());
        };
        if args.len() != params.len() {
            return Err("call arity".into());
        }
        let mut values = Vec::with_capacity(sig.params.len());
        for (&a, &p) in args.iter().zip(&params) {
            values.extend(self.flat_arg(a, p)?);
        }

        let (callee, local) = match *self.reach.world.pool.val(ptr) {
            Val::Global(g, _) => (Some(g), None),
            Val::Local(l, _) => (None, self.methods.get(&l.0).copied()),
            _ => (None, None),
        };
        let direct = match callee.map(|g| (g, unsupported_feature(&self.reach.world.pool, g))) {
            Some((_, Some((stub, feature)))) => {
                Some(self.decls.unsupported(self.module, stub, sig.clone(), feature)?)
            }
            Some((g, None)) => Some(self.decls.func(self.module, self.reach, g)?),
            None => local,
        };
        if let Some(f) = direct {
            self.callee_args(f, callee, &params, &mut values)?;
            let blocking = callee.is_some_and(|g| self.is_blocking_call(g));
            let guarded = callee.is_some_and(|g| c_unwind::guards(self.reach.world, g));
            let result = self.direct_call(f, &values, blocking, guarded)?;
            if let Some(g) = callee {
                self.reload_after(g)?;
            }
            return Ok(result);
        }
        let callee = self.val(ptr)?;
        let sigref = self.b.import_signature(sig);
        let call = self.b.ins().call_indirect(sigref, callee, &values);
        Ok(self.b.inst_results(call).to_vec())
    }
}
