// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! dotty's error on two exporters of one name and signature (`checkNoDoubleDeclaration` of
//! `PrepJSInterop`, `DoubleDefinition`).

use crate::Lower;
use syntax::ast::Span;
use syntax::diag::{Message, MessageId};
use tasty::{Erased, SymbolId, Type};

/// dotty's code of `DoubleDefinition`.
const DOUBLE_DEFINITION: u16 = 120;

/// An exporter of a class and where its export is written.
pub struct Exporter {
    pub sym: SymbolId,
    pub span: Span,
}

/// Reports dotty's E120 at `earlier`, an exporter that synthetic exporter `later` of the same
/// class repeats in name and erased signature: `@JSExport("x") def a` and `@JSExport("x") def b`;
/// the caller reports one error per position, as dotty's `UniqueMessagePositions`.
pub fn report_clash(l: &mut Lower, earlier: &Exporter, later: &Exporter) {
    let class = l.u.symbol(earlier.sym).owner.expect("an exporter's class");
    let kind = if l.u.is_module_class(class) { "object" } else { "class" };
    let owner = l.u.symbol(class).name.trim_end_matches('$').to_owned();
    let line = |l: &Lower, s: Span| {
        let (file, at) = l.sources.locate(s.point());
        file.offset_to_line(at) + 1
    };
    let text = format!(
        "Conflicting definitions:\n{} in {kind} {owner} at line {} and\n{} in {kind} {owner} at line {}\nhave the same type {} after erasure.\n\nConsider adding a @targetName annotation to one of the conflicting definitions\nfor disambiguation.",
        declaration(l, later.sym),
        line(l, later.span),
        declaration(l, earlier.sym),
        line(l, earlier.span),
        erased_info(l, earlier.sym),
    );
    let id = MessageId { code: DOUBLE_DEFINITION, kind: "Naming", explained: true };
    l.report_error(earlier.span, Message { text, id: Some(id) });
}

/// Shows exporter `m` as dotty's `showDcl`: `def $js$exported$meth$m(x: Int): Any`.
fn declaration(l: &mut Lower, m: SymbolId) -> String {
    let name = l.u.symbol(m).name.clone();
    let info = l.u.info(m);
    let shown = l.u.show_user(info);
    match shown.strip_prefix("=> ") {
        Some(result) => format!("def {name}: {result}"),
        None if shown.starts_with(['(', '[']) => format!("def {name}{shown}"),
        None => format!("def {name}: {shown}"),
    }
}

/// Shows the erased info of exporter `m`: `(x: Int): Object`.
fn erased_info(l: &mut Lower, m: SymbolId) -> String {
    let mut info = l.u.info(m);
    if let Type::Poly { result, .. } = *l.u.ty(info) {
        info = result;
    }
    let names: Vec<String> = match *l.u.ty(info) {
        Type::Method { params, .. } => {
            l.u.params_of(params).iter().map(|&(n, _)| l.u.name(n).to_owned()).collect()
        }
        _ => Vec::new(),
    };
    let (params, result) = l.u.erased_method(m);
    let params: Vec<String> =
        names.iter().zip(&params).map(|(n, p)| format!("{n}: {}", erased_name(p))).collect();
    format!("({}): {}", params.join(", "), erased_name(&result))
}

/// Shows erased type `e` as dotty prints it: `Int`, `Object`, `String[]`.
fn erased_name(e: &Erased) -> String {
    match e {
        Erased::Prim(c) => match c {
            'z' => "Boolean",
            'c' => "Char",
            'b' => "Byte",
            's' => "Short",
            'i' => "Int",
            'j' => "Long",
            'f' => "Float",
            _ => "Double",
        }
        .to_owned(),
        Erased::Unit => "Unit".to_owned(),
        Erased::Nothing => "Nothing".to_owned(),
        Erased::Null => "Null".to_owned(),
        Erased::Class(binary) | Erased::Value(binary, _) => {
            binary.rsplit(['.', '$']).find(|s| !s.is_empty()).unwrap_or(binary).to_owned()
        }
        Erased::Array(elem) => format!("{}[]", erased_name(elem)),
    }
}
