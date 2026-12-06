// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! Symbols as `scripts/typer-oracle` prints them: full names, and methods' erased signatures.

use crate::signatures::params_sig;
use names::nme;
use syntax::ast::print::quote;
use tasty::{Kind, SymbolId, Universe};

/// dotty's `fullName`: owners joined by `.`, each term owner between `s` and its enclosing class
/// as a `_$` before the name, the root and the empty package left out; the module class of `<:<`
/// as dotty gives it, `$:$$`; a context function parameter `contextual$N` as an empty name; the
/// owners of evidence `evidence$N` and wildcard parameters `_$N` with `$` for `<` and `>`.
pub fn full_name(u: &Universe, s: SymbolId) -> String {
    let mut out = String::with_capacity(u.full_name_len(s));
    push_full_name(u, s, &mut out);
    out
}

/// Appends `full_name(u, s)` to `out`.
fn push_full_name(u: &Universe, s: SymbolId, out: &mut String) {
    let name = &u.symbol(s).name;
    let digits = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let unique =
        name.len() > 2 && name.starts_with('$') && name.ends_with('$') && digits(&name[1..name.len() - 1]);
    let name = match name.as_str() {
        "<:<$" if u.symbol(s).kind == Kind::Class => "$:$$",
        n if n.strip_prefix(names::name_kinds::CONTEXT_FUNCTION_PARAM).is_some_and(digits) => "",
        _ if unique => &name[..name.len() - 1],
        _ => name.as_str(),
    };
    if s == u.root() {
        out.push_str(nme::EMPTY_PACKAGE);
        return;
    }
    let mut fillers = 0;
    let mut encl = u.symbol(s).owner;
    while let Some(e) = encl.filter(|&e| !matches!(u.symbol(e).kind, Kind::Class | Kind::Package)) {
        encl = u.symbol(e).owner;
        fillers += 1;
    }

    let start = out.len();
    if let Some(e) = encl.filter(|&e| e != u.root()) {
        push_full_name(u, e, out);
        out.push('.');
    }
    let derived = ["evidence$", "_$"].iter().any(|k| name.strip_prefix(k).is_some_and(digits));
    if derived && out[start..].contains(['<', '>']) {
        let prefix = out.split_off(start).replace(['<', '>'], "$");
        out.push_str(&prefix);
    }
    (0..fillers).for_each(|_| out.push_str("_$"));
    out.push_str(name);
}

/// `s` quoted, a method with its signature, as in `"scala.Predef$.println#(java.lang.Object)"`.
pub fn sym(u: &mut Universe, s: SymbolId) -> String {
    let mut text = full_name(u, s);
    if u.symbol(s).kind == Kind::Def && u.symbol(s).name != nme::CONSTRUCTOR {
        text.push_str(&format!("#({})", params_sig(u, s).join(",")));
    }
    quote(&text.encode_utf16().collect::<Vec<_>>())
}
