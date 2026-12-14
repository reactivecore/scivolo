//! The `enumeratum` quirk: the macro of enumeratum's value enums (`IntEnum`, `StringEnum`, …) asks
//! dotty's compiler context whether `-Yretain-trees` is set, `quotesImpl.ctx.settings.YretainTrees
//! .valueIn(quotesImpl.ctx.settingsState)`, and gives up without it. With the quirk,
//! `QuotesImpl.ctx` gives the overlay's context of exactly these members, which answer the option's
//! value (`overlay/src/dotty/tools/dotc/EnumeratumQuirk.scala`); without it, it is refused.
//! A macro lowered from TASTy sees the members declared by `lower`'s `tasty_nir/enumeratum.rs`.

use crate::interp::Flow;
use crate::natives::NativeFn;

const QUOTES: &str = "scala.quoted.runtime.impl.QuotesImpl";
const CTX: &str = "D3ctxL38dotty.tools.dotc.core.Contexts$ContextEO";

const HELPER: &str = "dotty.tools.dotc.EnumeratumQuirk$";
const HELPER_CONTEXT: &str = "D7contextL38dotty.tools.dotc.core.Contexts$ContextEO";

/// Finds the native of the quirk for method `sig` of `owner`: `QuotesImpl.ctx`.
pub fn method(owner: &str, sig: &str) -> Option<NativeFn> {
    (owner == QUOTES && sig == CTX).then_some(context as NativeFn)
}

/// `QuotesImpl.ctx` as `EnumeratumQuirk.context()`.
fn context(vm: &mut crate::Vm, _: &[u64]) -> Flow {
    let helper = vm.world.top(HELPER);
    let module = vm.module(helper)? as u64;
    let context = vm.world.member(helper, HELPER_CONTEXT);
    vm.call_global(context, &[module])
}
