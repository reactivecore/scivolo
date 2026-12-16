// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/Lower.scala
//! `dynmethod`, the method a structural call calls: the reflective proxy of the receiver's
//! class, found in its itable.

use super::body::FnBuilder;
use super::checks::NO_SUCH_METHOD;
use crate::R;
use crate::classes::method_key;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Value, types};
use cranelift_module::Module;
use nir::{StrId, ValId};

impl FnBuilder<'_, '_> {
    /// Finds the proxy of signature `sig` in the class of `obj` (`Lower.genDynmethodOp`):
    /// throws NullPointerException for a null `obj`, NoSuchMethodException with `sig` as message
    /// when the class has no such public method.
    pub fn dyn_method(&mut self, obj: ValId, sig: StrId) -> R<Value> {
        let ptr = self.decls.ptr;
        let o = self.val(obj)?;
        self.null_check_of(obj, o)?;
        self.reach.dyncalls.insert(sig);

        let rtti = self.load(ptr, o, 0);
        let table = self.load(ptr, rtti, self.decls.rtti.itable);
        let len = self.load(types::I64, rtti, self.decls.rtti.itable_len);
        let key = self.b.ins().iconst(types::I64, method_key(self.reach.world.pool.str(sig)) as i64);
        let lookup = self.decls.import(
            self.module,
            "scivolo_aot_dynmethod",
            &[ptr, types::I64, types::I64],
            Some(ptr),
        )?;
        let fref = self.module.declare_func_in_func(lookup, self.b.func);
        let call = self.b.ins().call(fref, &[table, len, key]);
        let proxy = self.b.inst_results(call)[0];

        let units: Vec<u16> = self.reach.world.pool.str(sig).encode_utf16().collect();
        let name = self.decls.string(self.module, self.reach, &units)?;
        let gv = self.module.declare_data_in_func(name, self.b.func);
        let name = self.b.ins().symbol_value(ptr, gv);
        let found = self.b.ins().icmp_imm_s(IntCC::NotEqual, proxy, 0);
        self.check(found, NO_SUCH_METHOD, &[name])?;
        Ok(proxy)
    }
}
