// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/printing/PlainPrinter.scala
//! Erased method types as dotty's backend errors show them: `(x: scala.scalajs.js.Any): Object`.

use lower::Lower;
use tasty::{Erased, SymbolId, Type};

/// The packages whose classes dotty shows by their names alone.
const OMITTED_PACKAGES: [&str; 2] = ["java.lang.", "scala."];

/// Shows the erased type of method `m`, its parameter lists flattened, with its parameter names.
pub fn erased_info(l: &mut Lower, m: SymbolId) -> String {
    let mut names = Vec::new();
    let mut info = l.u.info(m);
    if let Some(p) = l.u.poly(info) {
        info = p.result;
    }
    while let Type::Method { params, result, .. } = *l.u.ty(info) {
        names.extend(l.u.params_of(params).iter().map(|&(n, _)| l.u.name(n).to_owned()));
        info = result;
    }
    let (params, result) = l.u.erased_method(m);
    let params: Vec<String> =
        names.iter().zip(&params).map(|(n, p)| format!("{n}: {}", erased_name(p))).collect();
    format!("({}): {}", params.join(", "), erased_name(&result))
}

/// Shows erased type `e`: a primitive or a class of `java.lang` or `scala` by its name, another
/// class by its full name, an array as `Int[]`.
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
            let full = binary.trim_end_matches('$').replace('$', ".");
            let simple =
                OMITTED_PACKAGES.iter().find_map(|p| full.strip_prefix(p).filter(|s| !s.contains('.')));
            simple.map_or(full.clone(), str::to_owned)
        }
        Erased::Array(elem) => format!("{}[]", erased_name(elem)),
    }
}
