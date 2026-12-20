//! What an expansion that the VM ended with an exception or a missing class reports.

use super::VmMacros;
use crate::reflect::COMPLETING;
use tasty::Universe;
use typer::inlining::{MacroError, MacroRefusal, Reports};
use vm::{Thrown, VmError};

/// The class of the exception that aborts a macro expansion.
pub const STOP: &str = "scala.quoted.runtime.StopMacroExpansion";

/// The class of the error the VM throws for a missing class.
const NO_CLASS: &str = "java.lang.NoClassDefFoundError";

/// The class of the error the VM throws for a call beyond the stack's limit.
const STACK_OVERFLOW: &str = "java.lang.StackOverflowError";

impl VmMacros<'_> {
    /// Finds why a class the expansion with `result` used was not lowered from TASTy: recorded
    /// while it ran, or before for the missing class it failed with.
    pub fn tasty_refusal(&mut self, result: &Result<Vec<u32>, VmError>) -> Option<String> {
        let recorded = self.vm.world.take_missing_refusals().into_iter().next();
        let missing = match result {
            Err(VmError::Uncaught(thrown)) if thrown.classes.first().is_some_and(|c| c == NO_CLASS) => {
                thrown.header.split_once(": ").and_then(|(_, name)| self.vm.world.missing_refusal(name))
            }
            _ => None,
        };
        recorded.or(missing)
    }
}

/// Determines whether `thrown` is the error for a missing class that the sources of the run define,
/// which suspends the calling file (dotty's `Interpreter.MissingClassValidInCurrentRun`).
pub fn misses_class_of_run(thrown: &Thrown, u: &mut Universe) -> bool {
    if thrown.classes.first().is_none_or(|c| c != NO_CLASS) || u.compiles_scala_library() {
        return false;
    }
    let Some((_, name)) = thrown.header.split_once(": ") else { return false };
    u.class_of_binary_name(name)
        .is_some_and(|c| u.symbol(c).tree.is_none() && !u.is_java_defined(c) && !u.is_pickled(c))
}

/// Builds the error dotty reports for exception `thrown`, after the macro's `warnings`; a refusal
/// for the VM's `InternalError` of what it does not support, for a `StackOverflowError` and for
/// a `CyclicReference`, also as a cause or suppressed exception.
pub fn failure(thrown: &Thrown, warnings: Reports) -> MacroError {
    let class = thrown.classes.first().map_or("", String::as_str);
    let message = thrown.header.split_once(": ").map_or("", |(_, m)| m);
    if cyclic(thrown) {
        return MacroError::Unsupported(COMPLETING.into());
    }
    if class == STACK_OVERFLOW {
        return MacroError::Unsupported(MacroRefusal::gap("a macro implementation that overflows the stack"));
    }
    if let Some(what) = message.strip_prefix(typer::unpickle::UNSUPPORTED_PREFIX)
        && class == "java.lang.InternalError"
    {
        return MacroError::Unsupported(MacroRefusal::gap(format!(
            "a macro implementation the VM cannot run: {what}"
        )));
    }
    let mut msg = format!("Failed to evaluate macro.\n  Caused by class {class}: {message}");
    for f in thrown.frames.iter().skip(1) {
        let at = f.file.as_ref().map_or_else(String::new, |file| format!("{file}:{}", f.line));
        msg.push_str(&format!("\n    {}.{}({at})", f.class, f.method));
    }
    MacroError::Failed(warnings, msg)
}

/// Determines whether `thrown`, its cause or a suppressed exception is a `CyclicReference`.
fn cyclic(thrown: &Thrown) -> bool {
    thrown.classes.iter().any(|c| c == vm::CYCLIC)
        || thrown.cause.as_deref().is_some_and(cyclic)
        || thrown.suppressed.iter().any(cyclic)
}
