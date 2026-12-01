// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala

use super::super::Typer;
use tasty::SymbolId;

/// Sorts the implicit members `members` of class `c` in the order dotty names them
/// (`computeMemberNames`): the names of each parent's implicit members, parents in declaration
/// order and each with its own parents first, before the names `c` declares; members of one name
/// keep their order. Declaration order stands in for dotty's hash order of more than four names
/// (ADR 0151).
pub fn in_member_name_order(t: &mut Typer<'_>, c: SymbolId, members: &mut [SymbolId]) {
    let (mut visited, mut names) = (Vec::new(), Vec::new());
    add_names(t, c, &mut visited, &mut names);
    members.sort_by_key(|&m| {
        let name = &t.u.symbol(m).name;
        names.iter().position(|n| n == name).unwrap_or(names.len())
    });
}

fn add_names(t: &mut Typer<'_>, c: SymbolId, visited: &mut Vec<SymbolId>, names: &mut Vec<String>) {
    if visited.contains(&c) {
        return;
    }
    visited.push(c);
    t.complete(c);
    for parent in t.u.parents(c) {
        if let Some(p) = t.u.class_symbol(parent) {
            add_names(t, p, visited, names);
        }
    }

    for d in t.u.decls(c).unwrap_or_default() {
        let s = t.u.symbol(d);
        if s.is_implicit() && !names.contains(&s.name) {
            names.push(s.name.clone());
        }
    }
}
