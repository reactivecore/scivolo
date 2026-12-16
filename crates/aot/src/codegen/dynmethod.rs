// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/Lower.scala
//! Itable lookups: of interface methods, and in `dynmethod`, the method a structural call calls,
//! of the reflective proxy of the receiver's class.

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
        let proxy = self.itable_lookup("scivolo_aot_dynmethod", rtti, sig)?;

        let found = self.b.ins().icmp_imm_s(IntCC::NotEqual, proxy, 0);
        let (cont, fail) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(found, cont, &[], fail, &[]);
        self.b.switch_to_block(fail);
        let units: Vec<u16> = self.reach.world.pool.str(sig).encode_utf16().collect();
        let name = self.decls.string(self.module, self.reach, &units)?;
        let gv = self.module.declare_data_in_func(name, self.b.func);
        let name = self.b.ins().symbol_value(ptr, gv);
        self.throw_runtime(NO_SUCH_METHOD, &[name])?;
        self.b.switch_to_block(cont);
        Ok(proxy)
    }

    /// Calls C function `lookup` with the itable of the class whose metadata is `rtti`, its
    /// length and the key of `sig`; returns its result, the entry of `sig`.
    pub fn itable_lookup(&mut self, lookup: &'static str, rtti: Value, sig: StrId) -> R<Value> {
        let ptr = self.decls.ptr;
        let table = self.load(ptr, rtti, self.decls.rtti.itable);
        let len = self.load(types::I64, rtti, self.decls.rtti.itable_len);
        let key = self.b.ins().iconst(types::I64, method_key(self.reach.world.pool.str(sig)) as i64);
        let f = self.decls.import(self.module, lookup, &[ptr, types::I64, types::I64], Some(ptr))?;
        let fref = self.module.declare_func_in_func(f, self.b.func);
        let call = self.b.ins().call(fref, &[table, len, key]);
        Ok(self.b.inst_results(call)[0])
    }
}
