//! Macro expansion in the VM: the typer's macro calls run as the macro implementations' NIR,
//! their quotes unpickled into the typer's trees (ADR 0029).

mod annotations;
mod args;
mod failures;
mod host;
mod parked;
mod reflect;
mod show_code;
mod tasty_string;

pub use host::Settings;
pub use typer::inlining::Macros;

use failures::{STOP, failure, misses_class_of_run};
use host::Host;
use syntax::ast::Span;
use syntax::diag::Level;
use syntax::source::SourceFile;
use tasty::defn::CONTEXT_RESULT_COUNT;
use tasty::{Erased, SymbolId};
use typer::RefusalKind;
use typer::inlining::{
    AnnotationCall, Annotations, CHECKED_SOURCE, Expanded, Lent, MacroCall, MacroError, MacroRefusal,
    ParkedRun, SUSPENDED,
};
use vm::{Vm, VmError};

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
        let refused = |what: &str| MacroError::Unsupported(MacroRefusal::gap(what));
        if let Some(resumed) = self.resume(&mut lent, (&call.asked, annotations)) {
            return resumed;
        }
        let u = &mut *lent.0;
        let count = u.annotation_int(call.method, CONTEXT_RESULT_COUNT);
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
        let expansion = call.escaped.map_or(call.expansion, |e| e.span);
        let mut host = self.host(&mut lent, (call.owner, expansion), annotations);
        host.typer.expansion_file = call.escaped.and_then(|e| e.file);
        (host.typer.searched, host.typer.while_typing) = (call.asked.answered.clone(), call.while_typing);
        host.typer.completing = call.completing.clone();
        host.typer.checked_code = call.checked_code.as_deref().map(|c| SourceFile::new(CHECKED_SOURCE, c));
        host.typer.in_checked_code = call.in_checked_code;
        host.typer.checked_args = call.checked_args.clone();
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
        if let Some(resumed) = self.resume(&mut lent, (&call.asked, annotations)) {
            return resumed;
        }
        let (class, ctor, args) = annotations::instantiation(lent.0, lent.1, call.annotation)?;
        let mut host = self.host(&mut lent, (call.owner, call.span), annotations);
        host.annotating = true;
        host.typer.searched = call.asked.answered.clone();
        host.typer.in_checked_code = call.span.is_in_other_source();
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
        self.vm.set_quirks(self.settings.quirks);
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
        (u, tpd, names, fresh): Lent<'_>,
        host: Box<dyn vm::QuoteHost>,
        result: Result<Vec<u32>, VmError>,
    ) -> Result<Expanded, MacroError> {
        let refused = |what: &str| MacroError::Unsupported(MacroRefusal::gap(what));
        let mut host = self.hand_back((&mut *u, tpd, names, fresh), host);
        if let Some(parked) = self.vm.take_parked() {
            let wanted = host.typer.wanted.take().expect("the search the expansion parked in");
            let run = ParkedRun(parked.number());
            self.vm.push_parked(host, parked);
            return Err(MacroError::Search(wanted, Some(run)));
        }
        let from_tasty = self.tasty_refusal(&result);
        let unsupported = self.vm.take_unsupported();
        match (result, host.refusal.take()) {
            (_, Some(why)) if why.kind == RefusalKind::Search => match host.typer.wanted {
                Some(wanted) => Err(MacroError::Search(wanted, None)),
                None => Err(MacroError::Unsupported(why)),
            },
            (_, Some(why)) => Err(MacroError::Unsupported(why)),
            _ if let Some(why) = from_tasty => {
                Err(refused(&format!("a macro implementation read from TASTy: {why}")))
            }
            _ if let Some(what) = unsupported => {
                Err(refused(&format!("a macro implementation the VM cannot run: {what}")))
            }
            (result, None) if host.reported.iter().any(|r| r.0 == Level::Error) => {
                Err(MacroError::Reported(std::mem::take(&mut host.reported), result.is_err()))
            }
            (Ok(mut results), None) => {
                if results.is_empty() {
                    results =
                        host.definitions.take().ok_or_else(|| refused("a macro annotation's result"))?;
                }
                let warnings = std::mem::take(&mut host.reported);
                let found = host.found_arguments();
                let annotations = std::mem::take(&mut host.made.annotations);
                let copied = std::mem::take(&mut host.made.copied);
                let exprs = host.quoted().map_err(|r| MacroError::Unsupported(r.into()))?;
                Ok(Expanded { exprs, results, warnings, found, annotations, copied })
            }
            (Err(VmError::Uncaught(thrown)), None) if thrown.classes.iter().any(|c| c == STOP) => {
                Err(MacroError::Aborted(std::mem::take(&mut host.reported)))
            }
            (Err(VmError::Uncaught(thrown)), None) if misses_class_of_run(&thrown, u) => {
                Err(MacroError::Unsupported(SUSPENDED.into()))
            }
            (Err(VmError::Uncaught(thrown)), None) => {
                Err(failure(&thrown, std::mem::take(&mut host.reported)))
            }
            (Err(e), None) => Err(refused(&format!("a macro implementation the VM cannot run: {e}"))),
        }
    }
}
