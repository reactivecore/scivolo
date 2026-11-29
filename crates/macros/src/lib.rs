//! Macro expansion in the VM: the typer's macro calls run as the macro implementations' NIR,
//! their quotes unpickled into the typer's trees (ADR 0029).

mod annotations;
mod args;
mod host;
mod reflect;
mod show_code;
mod tasty_string;

pub use host::Settings;
pub use typer::inlining::Macros;

use host::Host;
use syntax::ast::Span;
use syntax::diag::Level;
use syntax::source::SourceFile;
use tasty::{Erased, SymbolId};
use typer::inlining::{AnnotationCall, Annotations, Answer, Expanded, Lent, MacroCall, MacroError, Reports};
use vm::{Thrown, Vm, VmError};

/// The universe, trees and names the typer lends the expansion.
pub type Tables<'l> = (&'l mut tasty::Universe, &'l mut typer::tpd::Tpd, &'l mut syntax::names::Names);

/// Runs macro implementations in `vm`, the positions of their calls in `sources`.
pub struct VmMacros<'v> {
    pub vm: &'v mut Vm,
    pub sources: Vec<SourceFile>,
    pub settings: Settings,
}

impl Macros for VmMacros<'_> {
    fn expand(
        &mut self,
        mut lent: Lent<'_>,
        call: &MacroCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        let refused = |what: &str| MacroError::Unsupported(what.to_owned());
        let u = &mut *lent.0;
        let count = u.annotation_int(call.method, "scala.annotation.internal.ContextResultCount");
        if call.context > 0 && count != i32::try_from(call.context).ok() {
            return Err(refused(
                "a macro implementation returning a context function not erased to a parameter",
            ));
        }
        let module = u.binary_name(call.receiver);
        let by_name = call.context > 0 && args::quotes_by_name(u, call.method);
        let sig = u.method_signature(call.method).and_then(|s| {
            if call.context > 0 { args::quotes_last(&s, call.context, by_name) } else { Some(s) }
        });
        let sig = sig.ok_or_else(|| refused("a macro implementation without a method signature"))?;
        let (mut params, _) = u.erased_method(call.method);
        let quotes = Erased::Class(tasty::defn::QUOTES.into());
        params.extend((1..call.context).map(|_| quotes.clone()));
        if call.context > 0 {
            params.push(if by_name { Erased::function0() } else { quotes });
        }
        if params.len() != call.args.len() {
            return Err(refused("a macro implementation with erased parameters"));
        }
        let mut flat = Vec::new();
        for (a, p) in call.args.iter().zip(&params) {
            args::flatten(a, p, &mut flat).map_err(refused)?;
        }
        let mut host = self.host(&mut lent, (call.owner, call.expansion), annotations);
        (host.typer.searched, host.typer.while_typing) = (call.searched.clone(), call.while_typing);
        let args = args::numbered(flat, &mut host);
        let (host, result) = self.vm.expand_macro(host, (&module, &sig), &args);
        self.finish(lent, host, result.map(|r| vec![r]))
    }

    fn expand_annotation(
        &mut self,
        mut lent: Lent<'_>,
        call: &AnnotationCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        let (class, ctor, args) = annotations::instantiation(lent.0, lent.1, call.annotation)?;
        let mut host = self.host(&mut lent, (call.owner, call.span), annotations);
        host.annotating = true;
        let definition = host.add_tree(call.definition);
        let companion = call.companion.map_or(-1, |c| host.add_tree(c) as i32);
        let (host, result) = self.vm.expand_annotation(host, (&class, &ctor), &args, (definition, companion));
        self.finish(lent, host, result.map(|_| Vec::new()))
    }
}

impl VmMacros<'_> {
    /// A host of the tables of `lent` for an expansion owned by `owner` at `span`.
    fn host(
        &mut self,
        lent: &mut Lent<'_>,
        (owner, span): (SymbolId, Span),
        annotations: &Annotations,
    ) -> Box<Host> {
        let at = (span, std::mem::take(&mut self.sources), self.settings.clone());
        let mut host = Host::new((&mut *lent.0, &mut *lent.1, &mut *lent.2), owner, at);
        host.typer.annotations = annotations.clone();
        host.fresh = std::mem::take(lent.3);
        Box::new(host)
    }

    /// What the expansion of `host` made, the numbers `result` of the expressions it returned
    /// or none for the definitions the macro handed over; the tables handed back to `lent`.
    fn finish(
        &mut self,
        lent: Lent<'_>,
        host: Box<dyn vm::QuoteHost>,
        result: Result<Vec<u32>, VmError>,
    ) -> Result<Expanded, MacroError> {
        let refused = |what: &str| MacroError::Unsupported(what.to_owned());
        let mut host: Box<Host> = (host as Box<dyn std::any::Any>).downcast().expect("the macro's host");
        if let Err(why) = host.call_parents() {
            host.refusal.get_or_insert_with(|| why.to_owned());
        }
        host.restore((lent.0, lent.1, lent.2));
        *lent.3 = std::mem::take(&mut host.fresh);
        self.sources = std::mem::take(&mut host.sources);
        let from_tasty = self.tasty_refusal(&result);
        let unsupported = self.vm.take_unsupported();
        match (result, host.refusal.take()) {
            (_, Some(why)) if why == reflect::SEARCH => {
                Err(host.typer.wanted.map_or(MacroError::Unsupported(why), MacroError::Search))
            }
            (_, Some(why)) => Err(MacroError::Unsupported(why)),
            _ if let Some(why) = from_tasty => {
                Err(refused(&format!("a macro implementation read from TASTy: {why}")))
            }
            _ if let Some(what) = unsupported => {
                Err(refused(&format!("a macro implementation the VM cannot run: {what}")))
            }
            _ if host.reported.iter().any(|r| r.0 == Level::Error) => {
                Err(MacroError::Reported(std::mem::take(&mut host.reported)))
            }
            (Ok(mut results), None) => {
                if results.is_empty() {
                    results =
                        host.definitions.take().ok_or_else(|| refused("a macro annotation's result"))?;
                }
                let warnings = std::mem::take(&mut host.reported);
                let found = (host.typer.searched.iter())
                    .filter_map(|&(_, a)| if let Answer::Found(f) = a { Some(f) } else { None })
                    .collect();
                let annotations = std::mem::take(&mut host.made.annotations);
                Ok(Expanded { exprs: host.quoted().map_err(refused)?, results, warnings, found, annotations })
            }
            (Err(VmError::Uncaught(thrown)), None) if thrown.classes.iter().any(|c| c == STOP) => {
                Err(MacroError::Aborted(std::mem::take(&mut host.reported)))
            }
            (Err(VmError::Uncaught(thrown)), None) => {
                Err(failure(&thrown, std::mem::take(&mut host.reported)))
            }
            (Err(e), None) => Err(refused(&format!("a macro implementation the VM cannot run: {e}"))),
        }
    }

    /// Why a class the expansion with `result` used was not lowered from TASTy: recorded while
    /// it ran, or before for the missing class it failed with.
    fn tasty_refusal(&mut self, result: &Result<Vec<u32>, VmError>) -> Option<String> {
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

const STOP: &str = "scala.quoted.runtime.StopMacroExpansion";

/// The class of the error the VM throws for a missing class.
const NO_CLASS: &str = "java.lang.NoClassDefFoundError";

/// The error dotty reports for exception `thrown`, after the macro's `warnings`; a refusal for the VM's `InternalError` of what
/// it does not support.
fn failure(thrown: &Thrown, warnings: Reports) -> MacroError {
    let class = thrown.classes.first().map_or("", String::as_str);
    let message = thrown.header.split_once(": ").map_or("", |(_, m)| m);
    if let Some(what) = message.strip_prefix(typer::unpickle::UNSUPPORTED_PREFIX)
        && class == "java.lang.InternalError"
    {
        return MacroError::Unsupported(format!("a macro implementation the VM cannot run: {what}"));
    }
    let mut msg = format!("Failed to evaluate macro.\n  Caused by class {class}: {message}");
    for f in thrown.frames.iter().skip(1) {
        let at = f.file.as_ref().map_or_else(String::new, |file| format!("{file}:{}", f.line));
        msg.push_str(&format!("\n    {}.{}({at})", f.class, f.method));
    }
    MacroError::Failed(warnings, msg)
}
