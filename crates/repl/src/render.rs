// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   repl/src/dotty/tools/repl/Rendering.scala
//   repl/src/dotty/tools/repl/ReplDriver.scala
//! The definitions of an input as dotty's `Rendering` prints them: `val x: Int = 1`,
//! `def f(x: Int): Int`, `// defined class C`.

use crate::line_names::PREFIX as WRAPPER_PREFIX;
use names::nme::REPL_SHOW_SUFFIX;
use names::{name_kinds, nme};
use syntax::source::Offset;
use tasty::tags::{ARTIFACT, LAZY, OBJECT, PRIVATE, SYNTHETIC};
use tasty::{Erased, Kind, SymbolId, Universe};
use typer::Typed;
use typer::tpd::{TNodeId, Tree};
use vm::{Vm, VmError};

/// How many lines a value prints at most, as dotty's `-Xrepl-print-height`.
const HEIGHT: i32 = 50;

/// A definition: its text, for a value the show method of its value, the point of its tree in
/// the input, whether it is a lazy value and whether it prints.
pub struct Definition {
    text: String,
    show: Option<String>,
    pub point: Option<Offset>,
    lazy: bool,
    pub printed: bool,
}

impl Definition {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether printing it initializes its module: a value that is not lazy.
    pub fn initializes(&self) -> bool {
        self.show.is_some()
    }

    /// Whether it prints although its module fails to initialize at a later value.
    pub fn before_init(&self) -> bool {
        self.lazy && self.printed
    }
}

/// The definitions of top-level object `object` in source order, `unprinted` not printing
/// (dotty's `ReplDriver.renderDefinitions`), with the points `points` gives their symbols.
pub fn definitions(
    u: &mut Universe,
    object: &str,
    unprinted: &[SymbolId],
    points: &[(SymbolId, Offset)],
) -> Vec<Definition> {
    let root = u.root();
    let Some(class) = u.module_class_in(root, object) else { return Vec::new() };
    let decls = u.symbol(class).decls.clone();
    let point = |d| points.iter().find(|&&(s, _)| s == d).map(|&(_, p)| p);
    let printed = |d| !unprinted.contains(&d);
    decls
        .into_iter()
        .filter_map(|d| Some(Definition { point: point(d), printed: printed(d), ..definition(u, d)? }))
        .collect()
}

/// The symbols of the definitions in wrapper template `template` of `typed` with the points of
/// their source-derived spans.
pub fn points(typed: &Typed, template: TNodeId) -> Vec<(SymbolId, Offset)> {
    let Tree::Template { body, .. } = *typed.tpd.tree(template) else { return Vec::new() };
    let defs = typed.tpd.items(body).iter().filter(|&&s| typed.tpd.span(s).is_source_derived());
    defs.filter_map(|&s| Some((typed.tpd.sym(s)?, typed.tpd.span(s).point()))).collect()
}

/// The values of wrapper template `template` of `typed` whose inferred type is `Unit`.
pub fn inferred_units(u: &mut Universe, typed: &Typed, template: TNodeId) -> Vec<SymbolId> {
    let Tree::Template { body, .. } = *typed.tpd.tree(template) else { return Vec::new() };
    let mut units = Vec::new();
    for &s in typed.tpd.items(body) {
        let (Tree::ValDef { tpt, .. }, Some(sym)) = (typed.tpd.tree(s), typed.tpd.sym(s)) else { continue };
        if matches!(typed.tpd.tree(*tpt), Tree::TypeTree { inferred: true }) {
            let info = u.info(sym);
            if u.erase(info) == Erased::Unit {
                units.push(sym);
            }
        }
    }
    units
}

/// How many of `values` are `res` values.
pub fn results(u: &Universe, values: &[SymbolId]) -> u32 {
    values.iter().filter(|&&v| is_res(&u.symbol(v).name)).count() as u32
}

fn is_res(name: &str) -> bool {
    name.strip_prefix(nme::REPL_RES_PREFIX)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn definition(u: &mut Universe, d: SymbolId) -> Option<Definition> {
    let s = u.symbol(d);
    let (name, kind, flags) = (s.name.clone(), s.kind, s.flags);
    let hidden = [PRIVATE, SYNTHETIC, ARTIFACT].iter().any(|&f| flags.has(f));
    let special = name.strip_prefix('<').is_some_and(|n| n.starts_with(char::is_alphabetic));
    let generated = name.ends_with(name_kinds::SETTER_SUFFIX) || is_default_getter(&name);
    if hidden || special || generated || name.ends_with(REPL_SHOW_SUFFIX) {
        return None;
    }
    let text = |text: String| Some(Definition { text, show: None, point: None, lazy: false, printed: true });
    match kind {
        Kind::Class => text(format!("// defined {}", u.show_repl_def(d))),
        Kind::Type if u.alias_of(d).is_some() => text(format!("// defined alias {}", u.show_repl_def(d))),
        Kind::Type => text(format!("// defined {}", u.show_repl_def(d))),
        Kind::Val if flags.has(OBJECT) => None,
        Kind::Val | Kind::Param if flags.has(LAZY) => {
            Some(Definition { lazy: true, ..text(u.show_repl_def(d))? })
        }
        Kind::Val | Kind::Param => {
            let info = u.info(d);
            let show = Some(tasty::encode(&format!("{name}{REPL_SHOW_SUFFIX}")));
            let text = match name.strip_suffix(nme::REPL_ASSIGN_SUFFIX) {
                Some(var) => format!("{var}: {}", u.show_repl(info)),
                None => u.show_repl_def(d),
            };
            Some(Definition { text, show, point: None, lazy: false, printed: true })
        }
        Kind::Def => text(u.show_repl_def(d)),
        Kind::Package | Kind::TypeParam => None,
    }
}

/// Whether `name` has the form `m$default$N` (dotty's `DefaultGetterName`).
fn is_default_getter(name: &str) -> bool {
    name.rsplit_once(name_kinds::DEFAULT_GETTER)
        .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The text that prints definition `d` of module `module` in `width` columns, running its show
/// method.
pub fn line(vm: &mut Vm, module: &str, d: &Definition, width: i32) -> Result<String, VmError> {
    let Some(method) = &d.show else { return Ok(d.text.clone()) };
    let prefix = format!("{} = ", d.text);
    let offset = prefix.lines().last().unwrap_or_default().encode_utf16().count() as i32;
    let shown = vm.show_value(module, method, [width, HEIGHT, offset])?;
    Ok(format!("{prefix}{}", strip_wrapper(&shown)))
}

/// `s` without a leading wrapper name `rs$line$N.` or `rs$line$N$` (dotty's `stripReplPrefix`).
fn strip_wrapper(s: &str) -> &str {
    match s.strip_prefix(WRAPPER_PREFIX) {
        Some(rest) => rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '$'),
        None => s,
    }
}

#[cfg(test)]
mod tests {
    use super::strip_wrapper;

    #[test]
    fn strips_the_wrapper_name() {
        assert_eq!(strip_wrapper("rs$line$3$C@1f"), "C@1f");
        assert_eq!(strip_wrapper("List(rs$line$3$C@1f)"), "List(rs$line$3$C@1f)");
    }
}
