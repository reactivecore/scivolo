//! Code that reports what executables lack and stops the program: the features Scala Native's
//! linker reports as unsupported, functions that cannot be compiled and calls of structural types.

use super::Decls;
use super::body::FnBuilder;
use crate::R;
use crate::blob::Blob;
use cranelift_codegen::Context;
use cranelift_codegen::ir::{InstBuilder, Signature, TrapCode, Value, types};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataId, FuncId, Linkage, Module};
use cranelift_object::ObjectModule;

/// The class whose static methods Scala Native's linker reports as unsupported features.
const UNSUPPORTED_FEATURE: &str = "scala.scalanative.runtime.UnsupportedFeature";

/// The methods of `UnsupportedFeature` with the stub each calls and the feature it names.
const FEATURES: [(&str, &str, &str); 3] = [
    ("threads", "UnsupportedFeature.threads", "threads"),
    ("virtualThreads", "UnsupportedFeature.virtualThreads", "virtual threads"),
    ("continuations", "UnsupportedFeature.continuations", "continuations"),
];

/// What a call of a structural type's method needs, which executables lack.
const STRUCTURAL_CALL: &str = "a call of a structural type's method (dynmethod)";

/// Names the stub and the feature of method `g` of `UnsupportedFeature`, which code that needs
/// a feature executables lack calls (`if !isContinuationsSupported then UnsupportedFeature.continuations()`).
pub fn unsupported_feature(pool: &nir::Pool, g: nir::GlobalId) -> Option<(&'static str, &'static str)> {
    if pool.top_name(g) != UNSUPPORTED_FEATURE {
        return None;
    }
    let method = pool.member_sig(g).and_then(vm::method_name)?;
    FEATURES.iter().find(|f| f.0 == method).map(|&(_, stub, feature)| (stub, feature))
}

impl Decls {
    /// Local function `name` with signature `sig` that reports `name` as unsupported `feature`
    /// and stops the program.
    pub fn unsupported(
        &mut self,
        module: &mut ObjectModule,
        name: &str,
        sig: Signature,
        feature: &str,
    ) -> R<FuncId> {
        let report = self.import(module, "scivolo_aot_missing", &[self.ptr], None)?;
        let ptr = self.ptr;
        self.define_generated(module, name, sig, |b, module| {
            let text = format!("{name}: {feature} are not supported in executables");
            let text = message(module, &format!("scivolo_aot_missing.{name}"), &text)?;
            report_and_stop(b, module, ptr, text, report);
            Ok(())
        })
    }
}

impl FnBuilder<'_, '_> {
    /// Stops the program at a call of a structural type's method (`dynmethod`), then continues in
    /// a block no code reaches; returns that block's null in place of the method.
    pub fn structural_call(&mut self) -> R<Value> {
        let name = self.func.map_or_else(String::new, |g| self.reach.world.name(g));
        stop_here(&mut self.b, self.module, self.decls, &format!("{name}: {STRUCTURAL_CALL}"))?;
        let unreachable = self.b.create_block();
        self.b.switch_to_block(unreachable);
        Ok(self.b.ins().iconst(self.decls.ptr, 0))
    }
}

/// A body for the function in `ctx` that reports `message` and stops the program.
pub fn missing(
    module: &mut ObjectModule,
    decls: &mut Decls,
    (ctx, fb): (&mut Context, &mut FunctionBuilderContext),
    message_text: &str,
) -> R<()> {
    let sig = ctx.func.signature.clone();
    ctx.clear();
    *fb = FunctionBuilderContext::new();
    ctx.func.signature = sig;
    let mut b = FunctionBuilder::new(&mut ctx.func, fb);
    let block = b.create_block();
    b.append_block_params_for_function_params(block);
    b.switch_to_block(block);
    stop_here(&mut b, module, decls, message_text)?;
    b.seal_all_blocks();
    b.finalize(module.target_config());
    Ok(())
}

/// Ends the current block of `b` with a call that reports `message_text` and a trap.
fn stop_here(
    b: &mut FunctionBuilder,
    module: &mut ObjectModule,
    decls: &mut Decls,
    message_text: &str,
) -> R<()> {
    decls.anon += 1;
    let text = message(module, &format!("scivolo_aot_missing.{}", decls.anon), message_text)?;
    let report = decls.import(module, "scivolo_aot_missing", &[decls.ptr], None)?;
    report_and_stop(b, module, decls.ptr, text, report);
    Ok(())
}

/// Local data `name` holding `text` as a C string.
fn message(module: &mut ObjectModule, name: &str, text: &str) -> R<DataId> {
    let id = module.declare_data(name, Linkage::Local, false, false).map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = text.bytes().chain([0]).collect();
    Blob { bytes, ..Default::default() }.define(module, id)?;
    Ok(id)
}

/// Calls `report` with C string `text` and traps.
fn report_and_stop(
    b: &mut FunctionBuilder,
    module: &mut ObjectModule,
    ptr: types::Type,
    text: DataId,
    report: FuncId,
) {
    let gv = module.declare_data_in_func(text, b.func);
    let text = b.ins().symbol_value(ptr, gv);
    let report = module.declare_func_in_func(report, b.func);
    b.ins().call(report, &[text]);
    b.ins().trap(TrapCode::unwrap_user(3));
}
