//! Slow paths: a failed null, bounds, division or cast check calls the runtime's `throwX` (or
//! another method that throws), then leaves through the instruction's unwind edge like any call
//! that threw.

use super::RUNTIME;
use super::body::FnBuilder;
use super::flow::{Fact, Flow};
use crate::R;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, TrapCode, Value};
use cranelift_module::{FuncId, Module};
use nir::{Next, Type, Val, ValId};

pub const NULL_POINTER: &str = "D16throwNullPointernEO";
pub const OUT_OF_BOUNDS: &str = "D16throwOutOfBoundsiinEO";
pub const DIVISION_BY_ZERO: &str = "D19throwDivisionByZeronEO";
pub const CLASS_CAST: &str = "D14throwClassCastR_R_nEO";
pub const NO_SUCH_METHOD: &str = "D17throwNoSuchMethodL16java.lang.StringnEO";

impl FnBuilder<'_, '_> {
    /// Continues where `ok` is nonzero; else throws with `throw(args)` of the runtime. Without
    /// arguments or a handler, the throwing block is shared by the function's checks.
    pub fn check(&mut self, ok: Value, throw: &'static str, args: &[Value]) -> R<()> {
        let shared = args.is_empty() && matches!(self.unwind, Next::None);
        let cont = self.b.create_block();
        if let Some(&fail) = self.fail_blocks.get(throw).filter(|_| shared) {
            self.b.ins().brif(ok, cont, &[], fail, &[]);
            self.b.switch_to_block(cont);
            return Ok(());
        }
        let fail = self.b.create_block();
        if shared {
            self.fail_blocks.insert(throw, fail);
        }
        self.b.set_cold_block(fail);
        self.b.ins().brif(ok, cont, &[], fail, &[]);
        self.b.switch_to_block(fail);
        self.throw_runtime(throw, args)?;
        self.b.switch_to_block(cont);
        Ok(())
    }

    /// Ends the current block with `throw(args)` of the runtime, which throws.
    pub fn throw_runtime(&mut self, throw: &str, args: &[Value]) -> R<()> {
        let runtime = self.reach.link_top(RUNTIME)?;
        let g = self.reach.world.member(self.reach.classes.get(runtime).name, throw);
        let f = self.decls.func(self.module, self.reach, g)?;
        let instance = self.module_instance(runtime)?;
        let all: Vec<Value> = std::iter::once(instance).chain(args.iter().copied()).collect();
        self.throwing_call(f, &all)
    }

    /// Continues where `ok` is nonzero; else calls `f(args)`, which throws.
    pub fn check_call(&mut self, ok: Value, f: FuncId, args: &[Value]) -> R<()> {
        let (cont, fail) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(ok, cont, &[], fail, &[]);
        self.b.set_cold_block(fail);
        self.b.switch_to_block(fail);
        self.throwing_call(f, args)?;
        self.b.switch_to_block(cont);
        Ok(())
    }

    /// Calls `f(args)`, which throws, and leaves through the unwind edge.
    fn throwing_call(&mut self, f: FuncId, args: &[Value]) -> R<()> {
        let fref = self.module.declare_func_in_func(f, self.b.func);
        self.b.ins().call(fref, args);
        let unwind = self.unwind.clone();
        self.after_call(&unwind)?;
        if let Some(after) = self.b.current_block() {
            self.b.set_cold_block(after);
        }
        self.b.ins().trap(TrapCode::unwrap_user(2));
        Ok(())
    }

    /// Whether NIR value `v` may be null: not a constant, `()`, a fresh object or of a non-nullable type.
    pub fn may_be_null(&self, v: ValId) -> bool {
        let pool = &self.reach.world.pool;
        match pool.val(v) {
            Val::Unit | Val::String(_) | Val::ClassOf(_) | Val::Const(_) => false,
            Val::Local(l, ty) => {
                let nullable = match pool.ty(*ty) {
                    Type::Ref { nullable, .. } | Type::Array { nullable, .. } => *nullable,
                    Type::Unit => false,
                    _ => true,
                };
                let known = |flow: &Flow| flow.knows(Fact::NonNull(l.0));
                nullable && !self.non_null.contains(&l.0) && !self.flow.as_ref().is_some_and(known)
            }
            _ => true,
        }
    }

    /// Throws NullPointerException if `obj`, the value of `v`, is null and `v` may be null.
    pub fn null_check_of(&mut self, v: ValId, obj: Value) -> R<()> {
        if !self.may_be_null(v) {
            return Ok(());
        }
        self.null_check(obj)?;
        if let (Some(flow), Val::Local(l, _)) = (&mut self.flow, self.reach.world.pool.val(v)) {
            flow.learn(Fact::NonNull(l.0));
        }
        Ok(())
    }

    pub fn null_check(&mut self, obj: Value) -> R<()> {
        let ok = self.b.ins().icmp_imm_s(IntCC::NotEqual, obj, 0);
        self.check(ok, NULL_POINTER, &[])
    }

    /// Throws unless `0 <= idx < len`.
    pub fn bounds_check(&mut self, idx: Value, len: Value) -> R<()> {
        let ok = self.b.ins().icmp(IntCC::UnsignedLessThan, idx, len);
        self.check(ok, OUT_OF_BOUNDS, &[idx, len])
    }
}
