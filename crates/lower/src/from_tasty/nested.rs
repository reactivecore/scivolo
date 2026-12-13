//! The macro calls and macro annotations of a file read from TASTy (ADR 0130, ADR 0149).

use syntax::diag::Level;
use syntax::source::SourceFile;
use typer::inlining::{
    AnnotationCall, Annotations, Expanded, Lent, MacroCall, MacroError, MacroRefusal, Macros, Quoted,
};

/// The refusal of a macro call in a file read from TASTy.
const NESTED_MACRO: &str = "a macro call in a macro implementation read from TASTy";

/// Runs macros whose call positions are in sources it can be given.
pub trait SourcedMacros: Macros {
    /// Replaces the sources of the call positions by `sources`; returns the ones before.
    fn swap_sources(&mut self, sources: Vec<SourceFile>) -> Vec<SourceFile>;
}

/// What the lowering of a file read from TASTy does with its macro calls and macro annotations.
pub enum MacroCalls<'m> {
    /// Expands each macro call to a throw of its refusal; refuses a macro annotation.
    Throw,
    /// Stops at the first macro call or macro annotation: the file is deferred.
    Defer,
    /// Runs them in `macros`; a failing macro call expands to a throw of why.
    Run(&'m mut dyn SourcedMacros),
}

/// The macros of a file read from TASTy: a call `calls` does not run expands to a throw of its
/// refusal, which refuses the macro running the file's code only where it reaches the call, as
/// the call of `Position.here` in a method of ScalaTest's `Assertions` that its `fail` macro does
/// not call.
pub struct Nested<'m> {
    pub calls: MacroCalls<'m>,
    /// The stand-in for the file's source, the positions of its calls.
    pub source: SourceFile,
    /// Whether a macro call or macro annotation was met under `MacroCalls::Defer`.
    pub deferred: bool,
}

impl Nested<'_> {
    /// Runs `expand` with the file's source as the positions of `macros`.
    fn in_source<T>(
        macros: &mut dyn SourcedMacros,
        source: &SourceFile,
        expand: impl FnOnce(&mut dyn SourcedMacros) -> T,
    ) -> T {
        let own = SourceFile::new(source.name.clone(), source.text.clone());
        let before = macros.swap_sources(vec![own]);
        let out = expand(&mut *macros);
        macros.swap_sources(before);
        out
    }
}

impl Macros for Nested<'_> {
    fn expand(
        &mut self,
        lent: Lent<'_>,
        call: &MacroCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        let (u, tpd, names, fresh) = lent;
        let why = match &mut self.calls {
            MacroCalls::Throw => NESTED_MACRO.to_owned(),
            MacroCalls::Defer => {
                self.deferred = true;
                return Err(MacroError::Unsupported(MacroRefusal::gap(NESTED_MACRO)));
            }
            MacroCalls::Run(macros) => {
                let lent = (&mut *u, &mut *tpd, &mut *names, &mut *fresh);
                match Nested::in_source(&mut **macros, &self.source, |m| m.expand(lent, call, annotations)) {
                    Err(MacroError::Search(search, run)) => return Err(MacroError::Search(search, run)),
                    Err(e) => format!("{NESTED_MACRO}: {}", failure(e)),
                    expanded => return expanded,
                }
            }
        };
        let reason = format!("{why} ({})", u.full_name(call.method));
        let throw = typer::unpickle::throw_unsupported(u, tpd, names, &reason)
            .map_err(|what| MacroError::Unsupported(MacroRefusal::gap(what)))?;
        Ok(Expanded {
            exprs: vec![Quoted::Tree(throw)],
            results: vec![0],
            warnings: Vec::new(),
            found: Vec::new(),
            annotations: Default::default(),
            copied: Default::default(),
        })
    }

    fn expand_annotation(
        &mut self,
        lent: Lent<'_>,
        call: &AnnotationCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        match &mut self.calls {
            MacroCalls::Throw => Err(MacroError::Unsupported(MacroRefusal::gap(NESTED_MACRO))),
            MacroCalls::Defer => {
                self.deferred = true;
                Err(MacroError::Unsupported(MacroRefusal::gap(NESTED_MACRO)))
            }
            MacroCalls::Run(macros) => {
                let expand = |m: &mut dyn SourcedMacros| m.expand_annotation(lent, call, annotations);
                match Nested::in_source(&mut **macros, &self.source, expand) {
                    Err(MacroError::Search(search, run)) => Err(MacroError::Search(search, run)),
                    Err(e) => Err(MacroError::Unsupported(MacroRefusal::gap(format!(
                        "{NESTED_MACRO}: {}",
                        failure(e)
                    )))),
                    expanded => expanded,
                }
            }
        }
    }
}

/// Why macro error `e` failed the expansion: the refusal, the failure, the first error reported.
fn failure(e: MacroError) -> String {
    match e {
        MacroError::Unsupported(why) => why.text,
        MacroError::Failed(_, msg) => msg.lines().next().unwrap_or_default().to_owned(),
        MacroError::Reported(reports, _) => {
            let first = reports.into_iter().find(|r| r.0 == Level::Error);
            first.map_or_else(|| "an error reported".to_owned(), |r| r.2)
        }
        MacroError::Aborted(_) => "an expansion stopped".to_owned(),
        MacroError::Search(..) => "a search".to_owned(),
    }
}
