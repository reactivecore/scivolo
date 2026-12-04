// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/cache/jvm/src/main/scala/coursier/cache/CacheChecksum.scala (parseChecksum)

/// The lengths of the hex checksums a checksum file may hold: MD5, SHA-1, SHA-256 and SHA-512.
const CHECKSUM_LENGTHS: [usize; 4] = [32, 40, 64, 128];

/// Reads the checksum in the text of a checksum file, as Coursier's `parseChecksum`: the first
/// line that is a hex checksum once its whitespace is removed, else the first such word, else
/// the first line whose hex words join to one. Returns it in lower case without leading zeros.
pub fn parse_checksum(text: &str) -> Option<String> {
    let lines: Vec<String> = text.lines().map(str::to_lowercase).collect();
    let whole_lines = lines.iter().map(|l| l.split_whitespace().collect::<String>());
    let words = lines.iter().flat_map(|l| l.split_whitespace().map(str::to_owned));
    let hex_words = lines.iter().map(|l| l.split_whitespace().filter(|w| is_hex(w)).collect::<String>());
    let found = whole_lines
        .chain(words)
        .chain(hex_words)
        .find(|c| is_hex(c) && CHECKSUM_LENGTHS.contains(&c.len()))?;
    Some(without_leading_zeros(&found))
}

/// Returns hex `text` without its leading zeros, for comparing checksums as numbers.
pub fn without_leading_zeros(text: &str) -> String {
    text.trim_start_matches('0').to_owned()
}

/// Determines whether `text` holds only lower-case hex digits.
fn is_hex(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_checksum_files_as_coursier() {
        let sha = "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567";
        let expected = Some(without_leading_zeros(sha));
        assert_eq!(parse_checksum(sha), expected);
        assert_eq!(parse_checksum(&format!("{sha}  foo.jar\n")), expected);
        assert_eq!(parse_checksum(&format!("SHA1(foo.jar)= {}", sha.to_uppercase())), expected);
        let spaced: Vec<String> =
            sha.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).into()).collect();
        assert_eq!(parse_checksum(&spaced.join(" ")), expected);
        assert_eq!(parse_checksum("<html>not found</html>"), None);
    }
}
