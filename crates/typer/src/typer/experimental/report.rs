// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/config/Feature.scala

use super::super::Typer;
use super::cc_exception::CcExperimental;
use super::marks::{Mark, message};
use syntax::ast::Span;
use tasty::SymbolId;

/// Reports a use at `span` of `marked.0`, which carries `mark` by the annotation of `marked.1`,
/// but of an experimental capture checking definition of `cc` where capture checking is enabled
/// (dotty's `checkExperimentalDef`, `checkPreviewDef`).
pub fn report_marked(
    t: &mut Typer,
    cc: &mut CcExperimental,
    marked: (SymbolId, SymbolId),
    mark: Mark,
    span: Span,
) {
    let (s, by) = marked;
    let cfg = t.files.cfgs.get(t.file_of(span));
    let cc_enabled = cfg.map_or(t.features, |c| c.features).capture_checking();
    if mark == Mark::Experimental && cc_enabled && cc.contains(t.u, s) {
        return;
    }
    let shown = t.syms.described(t.u, s);
    let text = message(t.u, by, mark);
    let msg = format!("{shown} is marked @{}{text}\n\n{}", mark.shown(), mark.use_site("definition"));
    t.error_at(span, msg);
}
