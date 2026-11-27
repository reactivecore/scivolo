// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractAPI.scala

use super::text::{body, modifiers, signature};
use super::{ClassHashes, ExtractApi, NameHash, hash};
use crate::Typer;
use crate::sbt::zinc_names::{class_name, zinc_name};
use crate::tpd::print::types;
use crate::tpd::{TNodeId, Tree};
use std::collections::BTreeMap;
use tasty::tags::{MACRO, PRIVATE, SEALED, TRAIT};
use tasty::{Kind, SymbolId};

/// The prefix of a super accessor's name (dotty's `SuperAccessorName`).
const SUPER_ACCESSOR: &str = "super$";

/// The prefix of the name of a class's local dummy, the owner of its statements.
const LOCAL_DUMMY: &str = "<local ";

impl ExtractApi {
    /// Hashes the API of class, trait or object class `c` (dotty's `apiClass`,
    /// `apiClassStructure`): its shell; per name and scope (`given`s and `implicit`s apart) the
    /// members it declares or inherits from bases not compiled by Scala 2, but the private ones,
    /// type parameters and its local dummy; for a trait its private fields; whether it declares
    /// a macro. A declared member adds its annotations and, an inline method, its body.
    pub fn class_hashes(&self, typer: &mut Typer, c: SymbolId) -> ClassHashes {
        let shell = hash(&self.shell(typer, c));
        let declared = typer.u.symbol(c).decls.clone();
        let mut members: Vec<SymbolId> = declared.clone();
        for base in typer.u.linearization(c).into_iter().skip(1).filter(|&b| !typer.u.is_scala2(b)) {
            let inherited = typer.u.symbol(base).decls.clone();
            members.extend(inherited.into_iter().filter(|m| !declared.contains(m)));
        }
        let mut by_name: BTreeMap<(String, bool), Vec<String>> = BTreeMap::new();
        for m in members {
            let sym = typer.u.symbol(m);
            if sym.flags.has(PRIVATE) || sym.kind == Kind::TypeParam || sym.name.starts_with(LOCAL_DUMMY) {
                continue;
            }
            let key = (zinc_name(typer.u, m).0, sym.is_implicit());
            let mut text = signature(typer.u, m);
            if declared.contains(&m) {
                text.push_str(&annotations(typer, m));
                if let Some(&d) = self.defs.get(&m) {
                    text.push_str(&type_annotations(typer, d));
                }
                if let Some(&rhs) = self.inline_bodies.get(&m) {
                    text.push_str(&self.inline_text(typer, m, rhs));
                }
            }
            by_name.entry(key).or_default().push(text);
        }
        let names = by_name.into_iter().map(|((name, implicit), mut texts)| {
            texts.sort();
            NameHash { name, implicit, hash: hash(&texts.join("\n")) }
        });
        let has_macro = declared.iter().any(|&m| typer.u.symbol(m).flags.has(MACRO));
        let private = match typer.u.symbol(c).flags.has(TRAIT) {
            true => hash(&private_fields(typer, &declared).join("\n")),
            false => 0,
        };
        let module = typer.u.is_module_class(c);
        ClassHashes {
            name: class_name(typer.u, c),
            module,
            shell,
            private,
            has_macro,
            names: names.collect(),
        }
    }

    /// The shell of class `c` as text: its modifiers, type parameters, self type, parents and
    /// sealed children.
    fn shell(&self, typer: &mut Typer, c: SymbolId) -> String {
        let mut out = vec![modifiers(typer.u, c), annotations(typer, c)];
        for p in typer.u.type_params(c) {
            out.push(signature(typer.u, p));
        }
        if let Some(own) = typer.u.given_self_type(c) {
            out.push(format!("self {}", types::whole(typer.u, own)));
        }
        for p in typer.u.parents(c) {
            out.push(format!("extends {}", types::whole(typer.u, p)));
        }
        if typer.u.symbol(c).flags.has(SEALED) {
            let children = typer.sealed_children(c).unwrap_or_default();
            out.extend(children.into_iter().map(|child| format!("child {}", class_name(typer.u, child))));
        }
        out.join("\n")
    }
}

/// The annotations the typed trees give definition `s`, with their arguments, as text.
fn annotations(typer: &mut Typer, s: SymbolId) -> String {
    let trees = typer.tpd.annotations(s).to_vec();
    trees.into_iter().map(|a| format!(" @{}", body(&typer.tpd, typer.names, typer.u, a))).collect()
}

/// The annotations with their arguments in the types definition `d` writes, those of its
/// parameters and result or right-hand side type, as text.
fn type_annotations(typer: &mut Typer, d: TNodeId) -> String {
    let tpd = &typer.tpd;
    let signature = |t: TNodeId| match *tpd.tree(t) {
        Tree::ValDef { tpt, .. } => Some(tpt),
        Tree::TypeDef { rhs, .. } => Some(rhs),
        _ => None,
    };
    let mut todo: Vec<TNodeId> = signature(d).into_iter().collect();
    if let Tree::DefDef { paramss, tpt, .. } = *tpd.tree(d) {
        let params = tpd.clause_items(paramss).iter().flat_map(|&c| tpd.items(c));
        todo.extend(params.filter_map(|&p| signature(p)).chain([tpt]));
    }
    let mut annots = Vec::new();
    while let Some(t) = todo.pop() {
        if let Tree::Annotated { annot, .. } = *tpd.tree(t) {
            annots.push(annot);
        }
        todo.extend(tpd.children(t).iter());
    }
    annots.into_iter().map(|a| format!(" @{}", body(&typer.tpd, typer.names, typer.u, a))).collect()
}

/// The signatures of the private fields, objects and super accessors among `declared`, sorted.
fn private_fields(typer: &mut Typer, declared: &[SymbolId]) -> Vec<String> {
    let mut out = Vec::new();
    for &m in declared {
        let sym = typer.u.symbol(m);
        let field = sym.flags.has(PRIVATE) && (sym.kind == Kind::Val || typer.u.is_module(m));
        if field || sym.name.starts_with(SUPER_ACCESSOR) {
            out.push(signature(typer.u, m));
        }
    }
    out.sort();
    out
}
