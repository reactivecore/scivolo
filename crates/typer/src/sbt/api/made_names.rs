use rustc_hash::FxHashMap;
use std::fmt::Write;
use syntax::names::Names;

/// The separators before the numbers of the names the typer makes in a body, by its order of
/// typing the file (dotty's `ContextFunctionParamName` and `UniqueNameKind("$")`).
const COUNTED: [&str; 2] = ["contextual$", "$"];

/// Numbers the names the typer made in `text`, as `contextual$7`, by their first occurrence in it,
/// so that the text says nothing of the bodies typed before; names written in the source stay.
pub fn numbered_within(names: &Names, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut numbers: FxHashMap<&str, usize> = FxHashMap::default();
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    let mut rest = text;
    while let Some(start) = rest.find(is_part) {
        out.push_str(&rest[..start]);
        let word = &rest[start..];
        let end = word.find(|c| !is_part(c)).unwrap_or(word.len());
        let (word, after) = word.split_at(end);
        match counted_prefix(word).filter(|_| !names.is_written(word)) {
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
    use super::numbered_within;
    use syntax::names::Names;

    #[test]
    fn numbers_made_names_by_their_first_occurrence() {
        let mut names = Names::default();
        let written = names.intern("w$4");
        names.written(written);
        let text = "(Ident contextual$7) x$3 contextual$9 contextual$7 w$4 f$default$2 $anon$5 $1 y";
        let want = "(Ident contextual$#0) x$#1 contextual$#2 contextual$#0 w$4 f$default$2 $anon$5 $1 y";
        assert_eq!(numbered_within(&names, text), want);
    }
}
