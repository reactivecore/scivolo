//! A source file typed and printed in the format of `scripts/typer-oracle`: the typed tree and
//! the diagnostics, or why the file falls back.

use crate::Fallback;
use crate::tpd::print::Printer;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use syntax::ast::print::quote;
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::diag::{Diagnostics, Level};
use syntax::names::{Names, to_utf16};
use syntax::parse::Parser;
use syntax::source::SourceFile;
use tasty::Universe;

/// The file name of javalib's TASTy jar, checked in.
pub const JAVALIB_TASTY_JAR: &str = "javalib-tasty-0.5.13.jar";

/// The file name of the TASTy of the JDK's declarations, checked in.
pub const JDK_DECLARATIONS_JAR: &str = "jdk-declarations.jar";

/// The file name of Scala's standard library jar.
const SCALA_LIBRARY_JAR: &str = "scala-library-3.9.0.jar";

/// The Scala Native libraries a Native program is typed against beside Scala's library.
const NATIVE_JARS: [&str; 3] =
    ["nativelib_native0.5_3-0.5.13.jar", "clib_native0.5_3-0.5.13.jar", "posixlib_native0.5_3-0.5.13.jar"];

/// Determines the library jars a Native program is typed against: those of `jvm_jars`, Scala
/// Native's libraries in `libs` after Scala's.
pub fn library_jars(libs: &Path) -> Vec<PathBuf> {
    let mut out = jvm_jars(libs);
    out.splice(1..1, NATIVE_JARS.map(|j| libs.join(j)));
    out
}

/// Determines the library jars a JVM program is typed against, as the JVM backend types: Scala's
/// library in `libs`, then javalib's TASTy and the JDK's declarations checked in beside the crate.
pub fn jvm_jars(libs: &Path) -> Vec<PathBuf> {
    jvm_library_jars(Some(libs.join(SCALA_LIBRARY_JAR)), checked_in)
}

/// Determines the jars a JVM program is typed against, in classpath order: Scala's library
/// `scala_library` unless the sources are it, then javalib's TASTy and the JDK's declarations,
/// located by `checked_in`.
pub fn jvm_library_jars(
    scala_library: Option<PathBuf>,
    checked_in: impl Fn(&str) -> PathBuf,
) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = scala_library.into_iter().collect();
    out.extend([JAVALIB_TASTY_JAR, JDK_DECLARATIONS_JAR].map(checked_in));
    out
}

/// Locates checked-in jar `name` beside the crate.
fn checked_in(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../libs").join(name)
}

/// The dump of `source` compiled with `options`; with `errors_first`, type errors are printed
/// even when the unit also hits an unsupported construct; with `inlined`, inline calls are
/// expanded and the tree line holds only the outermost `Inlined` trees.
pub fn dump(
    u: &mut Universe,
    source: &SourceFile,
    options: &[&str],
    errors_first: bool,
    inlined: bool,
) -> String {
    dump_with(u, source, options, (errors_first, inlined), None)
}

/// The dump of `source` compiled with `options` like `dump`, its macro calls expanded through
/// `macros`.
pub fn dump_with(
    u: &mut Universe,
    source: &SourceFile,
    options: &[&str],
    (errors_first, inlined): (bool, bool),
    macros: Option<&mut dyn crate::inlining::Macros>,
) -> String {
    let mut names = Names::default();
    let mut p = Parser::new(source, &mut names, Config::from_options(options));
    let root = p.parse();
    let cfg = p.s.cfg;
    let root = Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, source, cfg).unit(root);
    if p.s.diags.has_errors() {
        return "== syntax errors\n".into();
    }
    let mut b = String::new();
    let mut units = if errors_first { crate::Units::errors_first() } else { crate::Units::default() };
    units.set_typer_only(!inlined);
    units.stops_after_inlining = true;
    units.sources = vec![(SourceFile::new(source.name.clone(), source.text.clone()), 0)];
    match units.type_unit(u, &mut p.ast, (p.s.names, &mut p.fresh), (root, cfg), macros) {
        Ok(typed) => {
            let trees = if inlined { outermost_inlined(&typed.tpd, typed.root) } else { vec![typed.root] };
            let source_len = source.len();
            let mut printer =
                Printer { tpd: &typed.tpd, names: p.s.names, u: &mut *u, out: String::new(), source_len };
            if inlined {
                printer.out.push('[');
                for t in trees {
                    printer.out.push(' ');
                    printer.tree(t);
                }
                printer.out.push(']');
            } else {
                printer.tree(typed.root);
            }
            b.push_str(&printer.out);
            b.push('\n');
            if std::mem::take(&mut u.budgets.erasure_exhausted) {
                return format!("== unsupported {} @ -\n", tasty::ARRAY_OF_ITSELF);
            }
            let shown = typed.diags.items.iter().filter(|d| d.category.is_none_or(|c| cfg.warnings.shows(c)));
            p.s.diags.items.extend(shown.cloned());
            diagnostics(&p.s.diags, &mut b);
        }
        Err(Fallback::Unsupported { at, what, .. }) => {
            let at = if at.exists() { at.point().to_string() } else { "-".into() };
            writeln!(b, "== unsupported {what} @ {at}").unwrap();
        }
        Err(Fallback::Errors(diags)) => {
            b.push_str("_\n");
            diagnostics(&diags, &mut b);
        }
    }
    b
}

/// The `Inlined` trees of `t` not inside another one, in pre-order.
fn outermost_inlined(tpd: &crate::tpd::Tpd, t: crate::tpd::TNodeId) -> Vec<crate::tpd::TNodeId> {
    if matches!(tpd.tree(t), crate::tpd::Tree::Inlined { .. }) {
        return vec![t];
    }
    tpd.children(t).into_iter().flat_map(|c| outermost_inlined(tpd, c)).collect()
}

fn diagnostics(diags: &Diagnostics, b: &mut String) {
    for d in diags.unique() {
        let kind = if d.level == Level::Error { "E" } else { "W" };
        writeln!(b, "== {kind} {} {}", d.pos(), quote(&to_utf16(&d.message))).unwrap();
        if let Some(id) = d.id.filter(|_| d.level == Level::Error) {
            writeln!(b, "== C E{:03}", id.code as u32).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jar_names_carry_the_upstream_versions() {
        assert_eq!(JAVALIB_TASTY_JAR, testprograms::JAVALIB_TASTY);
        assert_eq!(SCALA_LIBRARY_JAR, testprograms::SCALA_LIBRARY);
        assert_eq!(NATIVE_JARS[..], testprograms::NATIVE_LIBRARY[1..4]);
    }
}
