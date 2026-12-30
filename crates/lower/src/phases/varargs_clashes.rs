// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ElimErasedValueType.scala
//   compiler/src/dotty/tools/dotc/transform/ElimRepeated.scala
//! The clashes of varargs forwarders with other members of their class.

use super::context_results::unflattened;
use super::varargs_forwarders::{has_varargs, java_varargs};
use crate::Lower;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::tags::PRIVATE;
use tasty::{Kind, SymbolId, TypeId};

/// A varargs forwarder with the erased signature of another member of its class.
pub struct Clash {
    /// The method the forwarder is for.
    pub meth: SymbolId,
    pub forwarder: SymbolId,
    pub member: SymbolId,
}

/// Reports `clash` in `class`, defined at `class_span`: its method at `meth_span` clashes with `member`: at the
/// method if the two match before erasure, else at the class, as `b` below, after `def b:
/// Array[String] ?=> Int` in a trait `A` (E120 of dotty's `checkNoConflict`):
/// `class D extends A { @varargs def b(x: String*): Int = 10 }`.
pub fn report_conflict(l: &mut Lower, class: SymbolId, clash: Clash, (class_span, meth_span): (Span, Span)) {
    let Clash { meth, forwarder, member } = clash;
    let site = l.u.this_type(class);
    let (shown, matching) =
        unflattened(l, &[member], |l| (shown_def(l, member), l.u.info_matches(site, forwarder, member)));
    if matching {
        let source = if has_varargs(l, meth) { "@varargs" } else { "@varargs (on overridden method)" };
        let text = format!("{source} produces a forwarder method that conflicts with {shown}");
        return l.report_error(meth_span, text);
    }
    let kind = match l.u.symbol(member).owner == Some(class) {
        true => "Conflicting definitions",
        false => "Name clash between defined and inherited member",
    };
    let forwarder = shown_def(l, forwarder);
    let text = format!(
        "{kind}:\n{shown} and\n{forwarder}\nhave the same type after erasure.\n\nConsider adding a \
         @targetName annotation to one of the conflicting definitions\nfor disambiguation."
    );
    let id = MessageId { code: ErrorMessageId::DoubleDefinition, kind: "Naming", explained: true };
    l.report_error(Span::at(class_span.point()), Message { text, id: Some(id) });
}

/// Shows method `m` as its definition: `def b(x: Array[? <: String]): Int`.
fn shown_def(l: &mut Lower, m: SymbolId) -> String {
    let (name, info) = (l.u.symbol(m).name.clone(), l.u.info(m));
    let shown = l.u.show_user(info);
    let shown = shown.strip_prefix("=> ").unwrap_or(&shown);
    let separator = if shown.starts_with(['(', '[']) { "" } else { ": " };
    format!("def {name}{separator}{shown}")
}

/// Finds the member of `class` named `name`, but a varargs forwarder and, for an override of
/// Java varargs, a Java varargs method, that has the erasure of method type `info`.
pub fn conflict(l: &mut Lower, class: SymbolId, name: &str, info: TypeId, java: bool) -> Option<SymbolId> {
    let erased = l.u.erased_method_type(info);
    for base in l.u.linearization(class) {
        for m in l.u.decls_named(base, name) {
            let s = l.u.symbol(m);
            if s.kind != Kind::Def || (base != class && s.flags.has(PRIVATE)) {
                continue;
            }
            if l.varargs_forwarders.contains(&m) || (java && java_varargs(l, m)) {
                continue;
            }
            if l.u.erased_method(m) == erased {
                return Some(m);
            }
        }
    }
    None
}
