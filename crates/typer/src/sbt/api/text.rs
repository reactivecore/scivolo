// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractAPI.scala

use crate::tpd::print::symbols::full_name;
use crate::tpd::print::{class_name, types};
use crate::tpd::{TNodeId, Tpd, Tree};
use std::fmt::Write;
use syntax::ast::constant::Constant;
use syntax::names::Names;
use tasty::tags::HASDEFAULT;
use tasty::{Kind, SymbolId, Type, Universe};

/// The modifiers, access and kind of `s` as text, the same in every run.
pub fn modifiers(u: &mut Universe, s: SymbolId) -> String {
    let flags = u.symbol(s).flags;
    let tags = (0..64u8).filter(|&t| tasty::tags::is_modifier(t) && flags.has(t));
    let mut out = format!("{:?}", u.symbol(s).kind);
    for t in tags {
        write!(out, " {}", tasty::tags::name(t)).unwrap();
    }
    if let Some(q) = u.access_qualifier(s) {
        write!(out, " within {}", full_name(u, q)).unwrap();
    }
    out
}

/// The signature of member `m` as text: its name, modifiers and info, a constructor's without
/// its result, which TASTy and sources give differently; an opaque type's with its right-hand
/// side, a method's with the positions of its parameters with defaults, a type alias's with its
/// right-hand side only.
pub fn signature(u: &mut Universe, m: SymbolId) -> String {
    let mut info = u.info(m);
    let name = u.symbol(m).name.clone();
    let mut out = format!("{name} {} :", modifiers(u, m));
    let params = u.symbol(m).decls.iter().filter(|&&p| u.symbol(p).kind == Kind::Param);
    let defaults: Vec<usize> =
        params.enumerate().filter(|&(_, &p)| u.symbol(p).flags.has(HASDEFAULT)).map(|(i, _)| i).collect();
    for i in defaults {
        write!(out, " default {i}").unwrap();
    }
    if u.symbol(m).is_opaque()
        && let Some(rhs) = u.opaque_rhs(m)
    {
        write!(out, " = {}", types::whole(u, rhs)).unwrap();
    }
    if let Some(alias) = u.alias_of(m) {
        return format!("{out} = {}", types::whole(u, alias));
    }
    if !u.is_constructor(m) {
        return format!("{out} {}", types::whole(u, info));
    }
    while let Type::Method { params, result, .. } | Type::Poly { params, result, .. } = *u.ty(info) {
        let params = u.params_of(params).to_vec();
        out.push_str(" (");
        for (n, p) in params {
            write!(out, "{}: {}, ", u.name(n).to_owned(), types::whole(u, p)).unwrap();
        }
        out.push(')');
        info = result;
    }
    out
}

/// Tree `t` and the trees under it as text without positions: each tree's class, symbol, type,
/// name and constant (dotty's `PositionedHasher` over an inline body).
pub fn body(tpd: &Tpd, names: &Names, u: &mut Universe, t: TNodeId) -> String {
    let mut out = String::new();
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        let node = tpd.get(t);
        out.push('(');
        out.push_str(&class_name(&node.tree));
        if let Some(s) = node.sym {
            write!(out, " {}", full_name(u, s)).unwrap();
        }
        if let Some(tpe) = node.tpe {
            write!(out, " :{}", types::whole(u, tpe)).unwrap();
        }
        match &node.tree {
            Tree::Ident { name } | Tree::Select { name, .. } => {
                write!(out, " {}", names.text(name.name)).unwrap()
            }
            Tree::Literal { value } => write!(out, " {}", constant(value)).unwrap(),
            _ => {}
        }
        out.push(')');
        let start = todo.len();
        tpd.extend_children(t, &mut todo);
        todo[start..].reverse();
    }
    out
}

/// Constant `c` as text, with its tag.
fn constant(c: &Constant) -> String {
    format!("#{}:{}", c.tag(), String::from_utf16_lossy(&c.string_value()))
}
