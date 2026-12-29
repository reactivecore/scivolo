use crate::Typer;
use crate::tpd::print::symbols::full_name;
use crate::tpd::{TNodeId, Tree};
use rustc_hash::{FxHashMap, FxHashSet};
use std::fmt::Write;

/// The separators before the numbers of the names the typer makes in a body, by its order of
/// typing the file (dotty's `ContextFunctionParamName` and `UniqueNameKind("$")`).
const COUNTED: [&str; 2] = ["contextual$", "$"];

/// Determines how `text::body` writes the names of the definitions in `t` that the typer numbered:
/// alone and after the terms around them; names written in the source left out.
pub fn made_within(typer: &Typer, t: TNodeId) -> FxHashSet<String> {
    let mut made = FxHashSet::default();
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        typer.tpd.extend_children(t, &mut todo);
        let Some(s) = typer.tpd.sym(t).filter(|_| is_definition(typer.tpd.tree(t))) else { continue };
        let name = typer.u.symbol(s).name.as_str();
        if counted_prefix(name).is_some() && !typer.names.is_written(name) {
            let full = full_name(typer.u, s);
            made.extend([name.to_owned(), full.rsplit('.').next().unwrap_or(&full).to_owned()]);
        }
    }
    made
}

/// Whether `tree` defines its symbol.
fn is_definition(tree: &Tree) -> bool {
    matches!(tree, Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. })
}

/// Numbers the names `made` in `text`, as `contextual$7`, by their first occurrence in it, so that
/// the text says nothing of the bodies typed before; other names, as those of parameters of the
/// method around, and quoted constants stay.
pub fn numbered_within(made: &FxHashSet<String>, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut numbers: FxHashMap<&str, usize> = FxHashMap::default();
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    let mut rest = text;
    while let Some(start) = rest.find(|c| is_part(c) || c == '"') {
        out.push_str(&rest[..start]);
        let word = &rest[start..];
        if word.starts_with('"') {
            let (constant, after) = word.split_at(quoted_len(word));
            out.push_str(constant);
            rest = after;
            continue;
        }
        let end = word.find(|c| !is_part(c)).unwrap_or(word.len());
        let (word, after) = word.split_at(end);
        match counted_prefix(word).filter(|_| made.contains(word)) {
            Some(prefix) => {
                let next = numbers.len();
                let number = *numbers.entry(word).or_insert(next);
                write!(out, "{prefix}#{number}").unwrap();
            }
            None => out.push_str(word),
        }
        rest = after;
    }
    out + rest
}

/// The length of the quoted constant `text` starts with, up to its closing quote not escaped.
fn quoted_len(text: &str) -> usize {
    let mut escaped = false;
    let closing = text.char_indices().skip(1).find(|&(_, c)| {
        let closes = c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        closes
    });
    closing.map_or(text.len(), |(at, _)| at + 1)
}

/// The part of `name` before its number if it is spelled as one the typer counts, neither a
/// default getter nor a class or method numbered by its place.
fn counted_prefix(name: &str) -> Option<&str> {
    let prefix = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let numbered = prefix.len() < name.len() && COUNTED.iter().any(|sep| prefix.ends_with(sep));
    (numbered && prefix.len() > 1 && !prefix.contains("$default$") && !prefix.contains("$anon"))
        .then_some(prefix)
}

#[cfg(test)]
mod tests {
    use super::{FxHashSet, numbered_within};

    fn made(names: &[&str]) -> FxHashSet<String> {
        names.iter().map(|&n| n.to_owned()).collect()
    }

    #[test]
    fn numbers_made_names_by_their_first_occurrence() {
        let made = made(&["contextual$7", "contextual$9", "x$3"]);
        let text = "(Ident contextual$7) x$3 contextual$9 contextual$7 w$4 f$default$2 $anon$5 $1 y";
        let want = "(Ident contextual$#0) x$#1 contextual$#2 contextual$#0 w$4 f$default$2 $anon$5 $1 y";
        assert_eq!(numbered_within(&made, text), want);
    }

    #[test]
    fn keeps_constants() {
        let text = r#"(Literal #String:"x$3 \" x$3") x$3 (Literal #String:"x$3")"#;
        let want = r#"(Literal #String:"x$3 \" x$3") x$#0 (Literal #String:"x$3")"#;
        assert_eq!(numbered_within(&made(&["x$3"]), text), want);
    }
}
