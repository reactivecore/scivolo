//! Reads Java `.properties` files, as `java.util.Properties.load`.

/// The blanks `java.util.Properties` skips around keys and separators.
const BLANKS: [char; 3] = [' ', '\t', '\x0c'];

/// Reads the entries of `.properties` text in order: lines end in `\n`, `\r\n` or `\r`; one entry
/// per logical line (a line ending in an odd number of `\` continues on the next); `#` and `!`
/// lines are comments; the key ends at the first unescaped `=`, `:` or blank; `\t`, `\n`, `\r`,
/// `\f` and `\uXXXX` escapes are decoded, surrogate pairs included. Refuses malformed `\u` escapes.
pub fn parse_properties(text: &str) -> Result<Vec<(String, String)>, String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut entries = Vec::new();
    let mut lines = text.split('\n');
    while let Some(first) = lines.next() {
        let mut line = first.trim_start_matches(BLANKS).to_owned();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        while continues(&line) {
            line.pop();
            match lines.next() {
                Some(next) => line.push_str(next.trim_start_matches(BLANKS)),
                None => break,
            }
        }
        let (key, value) = split(&line);
        entries.push((unescape(key)?, unescape(value)?));
    }
    Ok(entries)
}

/// Determines whether `line` ends in an odd number of backslashes.
fn continues(line: &str) -> bool {
    line.chars().rev().take_while(|&c| c == '\\').count() % 2 == 1
}

/// Splits logical line `line` into its key and value, both still escaped.
fn split(line: &str) -> (&str, &str) {
    let mut key_end = line.len();
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '=' | ':' => {
                key_end = i;
                break;
            }
            c if BLANKS.contains(&c) => {
                key_end = i;
                break;
            }
            _ => {}
        }
    }
    let rest = line[key_end..].trim_start_matches(BLANKS);
    let rest = rest.strip_prefix(['=', ':']).unwrap_or(rest).trim_start_matches(BLANKS);
    (&line[..key_end], rest)
}

/// Decodes the backslash escapes in `text`.
fn unescape(text: &str) -> Result<String, String> {
    let mut units: Vec<u16> = Vec::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            units.extend(c.encode_utf16(&mut [0; 2]).iter());
            continue;
        }
        let decoded = match chars.next() {
            None => break,
            Some('t') => '\t',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('f') => '\x0c',
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                let unit = (hex.len() == 4).then(|| u16::from_str_radix(&hex, 16).ok()).flatten();
                units.push(unit.ok_or_else(|| format!("malformed \\u{hex} escape"))?);
                continue;
            }
            Some(other) => other,
        };
        units.extend(decoded.encode_utf16(&mut [0; 2]).iter());
    }
    String::from_utf16(&units).map_err(|_| "a \\u escape names half a surrogate pair".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_properties_as_java() {
        let text = "# comment\r! also\r\n  a.host = repo.example.com\na.password:p\\=w\\u0041\\uD83D\\ude00\n\
                    b.user long \\\n    value\nc\n";
        let expected =
            [("a.host", "repo.example.com"), ("a.password", "p=wA😀"), ("b.user", "long value"), ("c", "")];
        let entries = parse_properties(text).unwrap();
        assert_eq!(entries, expected.map(|(k, v)| (k.to_owned(), v.to_owned())));
        assert!(parse_properties("a=\\u00g1").is_err() && parse_properties("a=\\uD83D").is_err());
    }
}
