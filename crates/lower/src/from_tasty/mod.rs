// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/fromtasty/TASTYRun.scala
//   compiler/src/dotty/tools/dotc/fromtasty/ReadTasty.scala
//! The NIR of a library's TASTy files, as dotty's `-from-tasty` run compiles them.

mod java_types;
mod source;

use crate::attributed::at_point;
use crate::{Backend, NirFile, Refusal};
use std::panic::{AssertUnwindSafe, catch_unwind};
use syntax::config::Config;
use syntax::diag::{Diagnostics, Level};
use syntax::names::{FreshNames, Names};
use syntax::source::Sources;
use tasty::Universe;
use typer::Fallback;
use typer::inlining::{AnnotationCall, Annotations, Expanded, Lent, MacroCall, MacroError, Macros, Quoted};
use typer::tpd::Tpd;

/// The refusal of a macro call in a file read from TASTy.
const NESTED_MACRO: &str = "a macro call in a macro implementation read from TASTy";

/// Lowers TASTy files of a library to NIR, each in a universe of its own.
pub struct FromTasty<'a> {
    /// Opens a universe over the library and the jars the files are read from.
    open: &'a mut dyn FnMut() -> Universe,
}

impl<'a> FromTasty<'a> {
    /// Creates the lowering of files read from the universes `open` gives.
    pub fn new(open: &'a mut dyn FnMut() -> Universe) -> Self {
        FromTasty { open }
    }

    /// Compiles the TASTy file of top-level name `top` (`a.B` for `a/B.tasty`) into the NIR files
    /// of its top-level classes and objects, as dotty's `-from-tasty` run does
    /// (`TASTYRun`, `ReadTasty.readTASTY`) with Scala Native's phases: reads it whole
    /// (`unpickle::top_level`), expands its inline calls (`Units::finish_unpickled`), then runs
    /// the lowering. A member whose body is not read, and a macro call, throw
    /// `java.lang.InternalError` with why. Refused, with the name: no such file, a file without
    /// positions, a refused read, or an inline call or tree the inlining or lowering does not
    /// support.
    pub fn compile(&mut self, top: &str) -> Result<Vec<NirFile>, Refusal> {
        let mut u = (self.open)();
        let run = catch_unwind(AssertUnwindSafe(|| lowered(&mut u, top)));
        let lowered = run.unwrap_or_else(|panic| Err(crate::output::panicked(&*panic)));
        lowered.map_err(|what| Refusal { what: format!("{what} ({top})"), diags: Diagnostics::default() })
    }

    /// Compiles the Java interface of top-level name `top` read from a class file into its NIR
    /// file, as a Scala trait of its abstract methods (`java_types::interface_tree`); no files
    /// for a name not defined by Java, which stays a missing class. Refused, with the name: a
    /// Java class, a generic interface, a member with code, or what the lowering does not
    /// support.
    pub fn compile_java(&mut self, top: &str) -> Result<Vec<NirFile>, Refusal> {
        let mut u = (self.open)();
        let run = catch_unwind(AssertUnwindSafe(|| java_lowered(&mut u, top)));
        let lowered = run.unwrap_or_else(|panic| Err(crate::output::panicked(&*panic)));
        lowered.map_err(|what| Refusal { what: format!("{what} ({top})"), diags: Diagnostics::default() })
    }
}

/// The NIR file of the Java interface of top-level name `top` in `u`, or why not.
fn java_lowered(u: &mut Universe, top: &str) -> Result<Vec<NirFile>, String> {
    let (mut tpd, mut names, mut fresh) = (Tpd::default(), Names::default(), FreshNames::default());
    let Some(root) = java_types::interface_tree(u, &mut tpd, &mut names, top)? else { return Ok(Vec::new()) };
    let src = syntax::source::SourceFile::new(format!("{}.class", top.replace('.', "/")), String::new());
    let cfgs = [Config::from_options(&[])];
    let mut diags = Diagnostics::default();
    let generate = (Backend::Native, crate::codegen::unit);
    crate::lower_trees(
        u,
        (&mut tpd, &mut diags),
        root,
        (&mut names, &mut fresh),
        (Sources::one(&src), &cfgs),
        generate,
    )
    .map_err(|e| format!("the lowering does not support {}", e.what))
}

/// The NIR files of the TASTy file of top-level name `top` in `u`, or why not.
fn lowered(u: &mut Universe, top: &str) -> Result<Vec<NirFile>, String> {
    let path = format!("{}.tasty", top.replace('.', "/"));
    let file = u.load_file(&path).map_err(|e| format!("an unreadable TASTy file: {e:?}"))?;
    let file = file.ok_or("a top-level name without a TASTy file")?;
    let src = source::stand_in(u, file).ok_or("a TASTy file without its source's path and lines")?;
    let located = Sources::one(&src);

    let (mut tpd, mut names, mut fresh) = (Tpd::default(), Names::default(), FreshNames::default());
    let read = typer::unpickle::top_level(u, &mut tpd, &mut names, file)
        .map_err(|what| format!("reading TASTy does not support {what}"))?;
    let finished = typer::Units::default().finish_unpickled(
        u,
        (tpd, read.tree),
        (&mut names, &mut fresh),
        Some(&mut Nested),
    );
    let mut typed = finished.map_err(|fallback| match fallback {
        Fallback::Unsupported { at, what } => {
            format!("the inlining does not support {what}{}", at_point(&located, at))
        }
        Fallback::Errors(diags) => {
            let first = diags.items.iter().find(|d| d.level == Level::Error).map(|d| d.message.clone());
            format!("type errors: {}", first.unwrap_or_default())
        }
    })?;

    let cfgs = [Config::from_options(&[])];
    let trees = (&mut typed.tpd, &mut typed.diags);
    let generate = (Backend::Native, crate::codegen::unit);
    crate::lower_trees(u, trees, typed.root, (&mut names, &mut fresh), (Sources::one(&src), &cfgs), generate)
        .map_err(|e| format!("the lowering does not support {}{}", e.what, at_point(&located, e.at)))
}

/// The macros of a file read from TASTy: each call expands to a throw of its refusal, which
/// refuses the macro running the file's code only where it reaches the call, as the call of
/// `Position.here` in a method of ScalaTest's `Assertions` that its `fail` macro does not call.
struct Nested;

impl Macros for Nested {
    fn expand(
        &mut self,
        (u, tpd, names, _): Lent<'_>,
        call: &MacroCall,
        _: &Annotations,
    ) -> Result<Expanded, MacroError> {
        let reason = format!("{NESTED_MACRO} ({})", u.full_name(call.method));
        let throw = typer::unpickle::throw_unsupported(u, tpd, names, &reason)
            .map_err(|what| MacroError::Unsupported(what.into()))?;
        let exprs = vec![Quoted::Tree(throw)];
        Ok(Expanded {
            exprs,
            results: vec![0],
            warnings: Vec::new(),
            found: Vec::new(),
            annotations: Default::default(),
        })
    }

    fn expand_annotation(
        &mut self,
        _: Lent<'_>,
        _: &AnnotationCall,
        _: &Annotations,
    ) -> Result<Expanded, MacroError> {
        Err(MacroError::Unsupported(NESTED_MACRO.into()))
    }
}
