// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//! The statement order of dotty's `Desugar.packageDef`: a package's top-level definitions, in
//! its file's package object, follow the package's other statements.

use crate::Lower;
use names::nme;
use syntax::ast::Span;
use syntax::source::Offset;
use typer::tpd::{List, Tree};

/// The top-level definitions of a package in the order of the source, and the end of the
/// package's statements.
pub struct PackageLayout {
    definitions: Vec<Span>,
    end: Offset,
}

/// Records the layout of package statements `stats` if they hold a file's package object.
pub fn record(l: &mut Lower, stats: List) {
    let stats = l.tpd.items(stats);
    let end = stats.iter().map(|&s| l.tpd.span(s)).filter(|s| s.exists()).map(|s| s.end()).max();
    let package_object = stats.iter().find(|&&s| {
        matches!(l.tpd.tree(s), Tree::TypeDef { .. })
            && l.tpd
                .sym(s)
                .is_some_and(|c| l.u.is_module_class(c) && is_top_level_object(&l.u.symbol(c).name))
    });
    let (Some(end), Some(&td)) = (end, package_object) else { return };
    let body = l.tpd.class_template(td).map(|t| l.tpd.items(t.body)).unwrap_or_default();
    let mut definitions: Vec<Span> = body.iter().map(|&s| l.tpd.span(s)).filter(|s| s.exists()).collect();
    definitions.sort_by_key(|s| s.start());
    definitions.dedup_by(|s, before| s.start() < before.end());
    if !definitions.is_empty() {
        l.moved_stats.packages.push(PackageLayout { definitions, end });
    }
}

/// Whether `name` is that of the class of a file's package object.
fn is_top_level_object(name: &str) -> bool {
    name.strip_suffix('$').is_some_and(|n| n.ends_with(nme::TOPLEVEL_SUFFIX))
}

/// Moves offset `at`, of the statements `moved` orders, to where it is in the package objects
/// of the recorded layouts: the top-level definitions of a package after its other statements,
/// those of nested packages first.
pub fn tree_offset(l: &Lower, mut at: Offset, moved: impl Fn(Offset) -> Offset) -> Offset {
    for layout in l.moved_stats.packages.iter().rev() {
        let spans: Vec<(Offset, Offset)> =
            layout.definitions.iter().map(|s| (moved(s.start()), s.end() - s.start())).collect();
        let total: Offset = spans.iter().map(|&(_, len)| len).sum();
        let (mut before, mut inside) = (0, None);
        for &(start, len) in &spans {
            if (start..=start + len).contains(&at) {
                inside = Some(layout.end - total + before + (at - start));
                break;
            }
            if start + len <= at {
                before += len;
            }
        }
        at = match inside {
            Some(moved) => moved,
            None if (spans[0].0..layout.end).contains(&at) => at - before,
            None => at,
        };
    }
    at
}
