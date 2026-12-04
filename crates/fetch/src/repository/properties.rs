//! Reads Java `.properties` files, as `java.util.Properties.load`.

/// Reads the entries of `.properties` text in order: one per logical line (a line ending in an
/// odd number of `\` continues on the next), `#` and `!` lines are comments, the key ends at
/// the first unescaped `=`, `:` or whitespace, and `\t`, `\n`, `\r`, `\f` and `\uXXXX` escapes are
/// decoded.
pub fn parse_properties(text: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut lines = text.lines();
    while let Some(first) = lines.next() {
        let mut line = first.trim_start().to_owned();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        while continues(&line) {
            line.pop();
            match lines.next() {
                Some(next) => line.push_str(next.trim_start()),
                None => break,
            }
        }
        entries.push(entry(&line));
    }
    entries
}

/// Determines whether `line` ends in an odd number of backslashes.
fn continues(line: &str) -> bool {
    line.chars().rev().take_while(|&c| c == '\\').count() % 2 == 1
}

/// Splits logical line `line` into its key and value, both unescaped.
fn entry(line: &str) -> (String, String) {
    let mut key_end = line.len();
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '=' | ':' | ' ' | '\t' | '\x0c' => {
                key_end = i;
                break;
            }
            _ => {}
        }
    }
    let rest = line[key_end..].trim_start_matches([' ', '\t', '\x0c']);
    let rest = rest.strip_prefix(['=', ':']).unwrap_or(rest).trim_start_matches([' ', '\t', '\x0c']);
    (unescape(&line[..key_end]), unescape(rest))
}

/// Decodes the backslash escapes in `text`.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\x0c'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_properties_as_java() {
        let text = "# comment\n! also\n  a.host = repo.example.com\na.password:p\\=w\\u0041\nb.user long \\\n    value\nc\n";
        let expected =
            [("a.host", "repo.example.com"), ("a.password", "p=wA"), ("b.user", "long value"), ("c", "")];
        let entries = parse_properties(text);
        assert_eq!(entries, expected.map(|(k, v)| (k.to_owned(), v.to_owned())));
    }
}
