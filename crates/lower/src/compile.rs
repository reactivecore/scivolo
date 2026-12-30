//! A source file through the whole frontend: parser, desugaring, typer, lowering.

use crate::{NirFile, TyperUnits, Waiting, lower_sources};
use syntax::ast::{Ast, NodeId, Span, Tree};
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::diag::Diagnostics;
use syntax::names::{FreshNames, Names};
use syntax::parse::Parser;
use syntax::source::{SourceFile, Sources};
use tasty::Universe;
use typer::inlining::Macros;
use typer::{Fallback, RefusalKind, Typed};

/// Why a source is refused, with the syntax or type errors behind it.
pub struct Refusal {
    pub what: String,
    pub diags: Diagnostics,
    /// The warnings of the refused unit that `diags` does not hold, which dotty prints beside
    /// its errors.
    pub warnings: Diagnostics,
    /// The kind of the typer's refusal if the typer refused the source.
    pub kind: Option<RefusalKind>,
}

impl Refusal {
    /// Makes refusal `what` without diagnostics.
    pub fn new(what: String) -> Self {
        Refusal { what, diags: Diagnostics::default(), warnings: Diagnostics::default(), kind: None }
    }

    /// Determines the message of this refusal on one line, as the drivers print it.
    pub fn one_line(&self) -> String {
        self.what.replace("\n  ", " ")
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.what)
    }
}

impl std::fmt::Debug for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.what)
    }
}

/// The NIR files of `source`, or why it is refused.
pub fn compile(u: &mut Universe, source: &SourceFile, options: &[&str]) -> Result<Vec<NirFile>, Refusal> {
    compile_with(u, source, Config::from_options(options), None).map(|(files, _)| files)
}

/// The NIR files and warnings of `source` under settings `cfg`, its macro calls expanded
/// through `macros`, or why it is refused.
pub fn compile_with(
    u: &mut Universe,
    source: &SourceFile,
    cfg: Config,
    macros: Option<&mut dyn Macros>,
) -> Result<(Vec<NirFile>, Diagnostics), Refusal> {
    let mut names = Names::default();
    let mut p = Parser::new(source, &mut names, cfg);
    let root = p.parse();
    let cfg = p.s.cfg;
    let root = Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, source, cfg).unit(root);
    if p.s.diags.has_errors() {
        let diags = std::mem::take(&mut p.s.diags);
        return Err(Refusal { diags, ..Refusal::new("syntax errors".into()) });
    }
    let parsed = std::mem::take(&mut p.s.diags);
    if is_empty_unit(&p.ast, root) {
        return Ok((Vec::new(), parsed));
    }
    let mut units = TyperUnits::default();
    units.source_names = vec![source.name.clone()];
    units.sources = vec![(source.clone(), 0)];
    let mut typed = match units.type_unit(u, &mut p.ast, (p.s.names, &mut p.fresh), (root, cfg), macros) {
        Ok(typed) => typed,
        Err(Fallback::Unsupported { what, at, kind }) => {
            let what = format!("the typer does not support {what}{}", at_point(source, at));
            return Err(Refusal { warnings: parsed, kind: Some(kind), ..Refusal::new(what) });
        }
        Err(Fallback::Errors(mut diags)) => {
            diags.preceded_by(&parsed);
            return Err(Refusal { diags, ..Refusal::new("type errors".into()) });
        }
    };
    typed.diags.preceded_by(&parsed);
    let sources = (Sources::one(source), cfg);
    let unit = (typed.root, Waiting::of(&mut typed, &mut units, Vec::new()));
    let trees = (&mut typed.tpd, &mut typed.diags);
    let lowered = lower_sources(u, trees, unit, (p.s.names, &mut p.fresh), sources);
    if typed.diags.has_errors() {
        typed.diags.drop_hidden();
        return Err(Refusal { diags: typed.diags, ..Refusal::new("type errors".into()) });
    }
    let files = lowered.map_err(|e| {
        let what = format!("the lowering does not support {}{}", e.what, at_point(source, e.at));
        Refusal { warnings: crate::attributed::warnings_of(&typed.diags), ..Refusal::new(what) }
    })?;
    Ok((files, typed.diags))
}

/// Whether `root` is the unit of a file without definitions, which dotty's parser makes
/// `EmptyTree` and which compiles to no classes.
fn is_empty_unit(ast: &Ast, root: NodeId) -> bool {
    match *ast.tree(root) {
        Tree::Empty => true,
        Tree::Thicket { trees } => trees.is_empty(),
        _ => false,
    }
}

/// ` at LINE:COLUMN` of span `at` in `source`, if it has a position there, the column 0-based as
/// dotty prints it.
fn at_point(source: &SourceFile, at: Span) -> String {
    if !at.exists() || at.is_in_other_source() {
        return String::new();
    }
    let point = at.without_inlined_call().point();
    format!(" at {}:{}", source.shown_line(point) + 1, source.column(point))
}

/// The NIR files of unit `typed`, the last of `units`, one per top-level name, under the default
/// settings.
pub fn lower(
    u: &mut Universe,
    (typed, units): (&mut Typed, &mut TyperUnits),
    (names, fresh): (&mut Names, &mut FreshNames),
    source: &SourceFile,
) -> crate::Result<Vec<NirFile>> {
    let unit = (typed.root, Waiting::of(typed, units, Vec::new()));
    let trees = (&mut typed.tpd, &mut Diagnostics::default());
    lower_sources(u, trees, unit, (names, fresh), (Sources::one(source), Config::default()))
}
