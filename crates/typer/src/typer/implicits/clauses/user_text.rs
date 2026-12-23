// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The `${X}` variables of an `implicitNotFound` message replaced by type arguments.

use super::super::super::Typer;
use tasty::{Type, TypeId};

/// Replaces each `${X}` of `raw` by the argument of the type parameter `X` among `names`
/// (dotty's `userDefinedErrorString`); `None` for another variable or an argument shown
/// otherwise.
pub fn substituted(t: &mut Typer<'_>, raw: &str, names: &[String], args: &[TypeId]) -> Option<String> {
    let mut pieces = Vec::new();
    let mut used = Vec::new();
    let mut rest = raw;
    while let Some(start) = rest.find("${") {
        let len = rest[start..].find('}')?;
        let name = rest[start + 2..start + len].trim();
        let &arg = names.iter().position(|n| n == name).and_then(|i| args.get(i))?;
        pieces.push(&rest[..start]);
        used.push(arg);
        rest = &rest[start + len + 1..];
    }

    let shown = arguments_text(t, &used)?;
    let mut out: String =
        pieces.into_iter().zip(shown).flat_map(|(piece, arg)| [piece.to_owned(), arg]).collect();
    out.push_str(rest);
    Some(out)
}

/// Type arguments `args` as dotty's message shows them, a constant with its type: `(1 : Int)`,
/// as `local_message_texts` shows the others, or as `show_user` where those clash, as `a.Box`
/// and `b.Box` that dotty shows as `a.Box` and `b.Box²`.
fn arguments_text(t: &mut Typer<'_>, args: &[TypeId]) -> Option<Vec<String>> {
    let is_constant = |t: &mut Typer<'_>, a: TypeId| matches!(t.u.ty(a), Type::Constant(..) | Type::Str(_));
    let others: Vec<TypeId> = args.iter().copied().filter(|&a| !is_constant(t, a)).collect();
    let texts = t.local_message_texts(&others);
    let texts =
        texts.or_else(|| others.iter().map(|&a| t.message_text(a).map(|_| t.u.show_user(a))).collect());
    let mut others = texts?.into_iter();
    let mut out = Vec::new();
    for &a in args {
        out.push(if is_constant(t, a) { t.found_text(a)? } else { others.next()? });
    }
    Some(out)
}
