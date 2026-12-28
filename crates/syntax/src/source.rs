// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/util/SourceFile.scala
//! A source file: its text and the line index dotty's `SourceFile` computes.

/// Byte offset into a source text.
pub type Offset = u32;

#[derive(Clone)]
pub struct SourceFile {
    pub name: String,
    pub text: String,
    /// The offset of every line start, then the text length as a sentinel.
    line_starts: Vec<Offset>,
    /// The UTF-16 units before each of `line_starts`, none for a text that is all ASCII.
    line_units: Vec<u32>,
    /// The lines of a wrapper before the first line of the file.
    header_lines: usize,
    /// Whether the text may be a prefix of the input, so EOF closes no indented region.
    pub maybe_incomplete: bool,
    /// The path from the source root that TASTy records, where it is not `name`.
    pub tasty_path: Option<String>,
}

impl SourceFile {
    /// A source whose text may be a prefix of the input, as REPL lines are.
    pub fn maybe_incomplete(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self { maybe_incomplete: true, ..Self::new(name, text) }
    }

    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        assert!(text.len() < crate::ast::span::MAX_SOURCE_LEN, "a source of at most 1 GiB");
        let bytes = text.as_bytes();
        let mut line_starts = vec![0];
        for (i, &b) in bytes.iter().enumerate() {
            let line_break = match b {
                b'\r' => bytes.get(i + 1) != Some(&b'\n'),
                b'\n' | 0x0C | 0x1A => true,
                _ => false,
            };
            if line_break {
                line_starts.push(i as Offset + 1);
            }
        }
        line_starts.push(text.len() as Offset);
        let line_units = if text.is_ascii() { Vec::new() } else { units_before(&text, &line_starts) };
        Self {
            name: name.into(),
            text,
            line_starts,
            line_units,
            header_lines: 0,
            maybe_incomplete: false,
            tasty_path: None,
        }
    }

    /// Makes a source whose first `lines` lines are a wrapper's, so that `shown_line` counts
    /// from the line after them.
    pub fn after_header(name: impl Into<String>, text: impl Into<String>, lines: usize) -> Self {
        Self { header_lines: lines, ..Self::new(name, text) }
    }

    /// The 0-based line of `offset` as messages, stack traces and macros show it; a wrapper's
    /// lines before the first one count as the first.
    pub fn shown_line(&self, offset: Offset) -> usize {
        self.offset_to_line(offset).saturating_sub(self.header_lines)
    }

    /// The path from the source root that TASTy records.
    pub fn tasty_path(&self) -> &str {
        self.tasty_path.as_deref().unwrap_or(&self.name)
    }

    pub fn len(&self) -> Offset {
        self.text.len() as Offset
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The 0-based line of `offset`, as dotty's `offsetToLine`.
    pub fn offset_to_line(&self, offset: Offset) -> usize {
        let line = self.line_starts.partition_point(|&s| s <= offset).saturating_sub(1);
        if offset >= self.len() { line.saturating_sub(1) } else { line }
    }

    /// The offsets the lines start at, without those of a wrapper before the first line.
    pub fn line_starts(&self) -> &[Offset] {
        &self.line_starts[self.header_lines..self.line_starts.len() - 1]
    }

    /// The offset of the first character of `line`.
    pub fn line_to_offset(&self, line: usize) -> Offset {
        self.line_starts[line]
    }

    /// The offset `units` UTF-16 units after `from`, as dotty's offsets count.
    pub fn advance_utf16(&self, from: Offset, units: usize) -> Offset {
        if self.line_units.is_empty() || !self.text.is_char_boundary(from as usize) {
            return from + units as Offset;
        }
        let target = self.utf16_units(from) as usize + units;
        let line = self.line_units.partition_point(|&n| n as usize <= target).saturating_sub(1);
        let (from, units) = match self.line_starts[line] {
            start if start > from => (start, target - self.line_units[line] as usize),
            _ => (from, units),
        };

        let rest = &self.text[from as usize..];
        let (mut n, mut bytes) = (0, 0);
        for c in rest.chars() {
            if n >= units {
                break;
            }
            n += c.len_utf16();
            bytes += c.len_utf8();
        }
        from + bytes as Offset + (units.saturating_sub(n)) as Offset
    }

    /// Counts the UTF-16 units before `offset`, dotty's offset of it; a byte past the text is one.
    pub fn utf16_units(&self, offset: Offset) -> u32 {
        if self.line_units.is_empty() || offset >= self.len() {
            let units = self.line_units.last().copied().unwrap_or(self.len());
            return if offset >= self.len() { units + (offset - self.len()) } else { offset };
        }
        let line = self.line_starts.partition_point(|&s| s <= offset).saturating_sub(1);
        let start = self.line_starts[line] as usize;
        let within = self.text.get(start..offset as usize).unwrap_or(&self.text[start..]);
        self.line_units[line] + within.encode_utf16().count() as u32
    }

    /// The offset `units` UTF-16 units before `from`.
    pub fn retreat_utf16(&self, from: Offset, units: usize) -> Offset {
        let before = self.text.get(..from as usize).unwrap_or("");
        let (mut n, mut bytes) = (0, 0);
        for c in before.chars().rev() {
            if n >= units {
                break;
            }
            n += c.len_utf16();
            bytes += c.len_utf8();
        }
        from.saturating_sub(bytes as Offset + units.saturating_sub(n) as Offset)
    }

    /// The offset of the start of the line containing `offset`.
    pub fn start_of_line(&self, offset: Offset) -> Offset {
        self.line_to_offset(self.offset_to_line(offset))
    }

    /// The offset after the last `\n` before `offset`, or 0.
    pub fn after_last_line_feed(&self, offset: Offset) -> Offset {
        let bytes = self.text.as_bytes();
        let mut start = self.start_of_line(offset.min(self.len()));
        while start > 0 && bytes[start as usize - 1] != b'\n' {
            start = self.start_of_line(start - 1);
        }
        start
    }

    /// The 0-based column of `offset` in its line, in UTF-16 units as dotty's.
    pub fn column(&self, offset: Offset) -> usize {
        let start = self.line_to_offset(self.offset_to_line(offset)) as usize;
        let end = (offset as usize).min(self.text.len());
        let units = self.text.get(start..end).map_or(0, |s| s.chars().map(char::len_utf16).sum());
        units + (offset as usize).saturating_sub(end)
    }
}

/// Counts the UTF-16 units of `text` before each of its line starts `starts`.
fn units_before(text: &str, starts: &[Offset]) -> Vec<u32> {
    let (mut units, mut from) = (0, 0);
    let before = starts.iter().map(|&start| {
        units += text[from..start as usize].encode_utf16().count() as u32;
        from = start as usize;
        units
    });
    before.collect()
}

/// The source files of one unit of several, whose offsets follow one another in the order given,
/// one byte apart.
pub struct Sources<'a> {
    files: Vec<(Offset, &'a SourceFile)>,
}

impl<'a> Sources<'a> {
    /// The sources `files`, unless together they reach the length spans may not.
    pub fn new(files: impl IntoIterator<Item = &'a SourceFile>) -> Result<Self, String> {
        let mut next = 0usize;
        let mut placed = Vec::new();
        for f in files {
            placed.push((next as Offset, f));
            next += f.text.len() + 1;
            if next >= crate::ast::span::MAX_SOURCE_LEN {
                return Err("sources of more than 1 GiB together".into());
            }
        }
        Ok(Sources { files: placed })
    }

    /// The one source `file`.
    pub fn one(file: &'a SourceFile) -> Self {
        Sources { files: vec![(0, file)] }
    }

    /// Each file with the offset its text starts at.
    pub fn files(&self) -> &[(Offset, &'a SourceFile)] {
        &self.files
    }

    /// The file `offset` is in and the offset in it.
    pub fn locate(&self, offset: Offset) -> (&'a SourceFile, Offset) {
        let (base, file) = self.files[self.index(offset)];
        (file, offset - base)
    }

    /// The index of the file `offset` is in.
    pub fn index(&self, offset: Offset) -> usize {
        self.files.partition_point(|&(base, _)| base <= offset).saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::{SourceFile, Sources};

    /// `advance_utf16` and `utf16_units` count as a walk over the whole text does.
    #[test]
    fn utf16_offsets_of_lines() {
        for text in ["a\nbc\n", "ä\r\n€b\n\u{1F600}c\n\nd", "\u{1F600}", ""] {
            let f = SourceFile::new("a", text);
            let mut units = 0;
            for (i, c) in text.char_indices() {
                assert_eq!(f.utf16_units(i as u32), units as u32, "{text:?} {i}");
                for (from, _) in text.char_indices().filter(|&(from, _)| from <= i) {
                    let before = text[..from].encode_utf16().count();
                    assert_eq!(f.advance_utf16(from as u32, units - before), i as u32, "{text:?} {from} {i}");
                }
                units += c.len_utf16();
            }
            let end = text.len() as u32;
            assert_eq!((f.advance_utf16(0, units), f.advance_utf16(0, units + 2)), (end, end + 2));
            assert_eq!((f.utf16_units(end), f.utf16_units(end + 2)), (units as u32, units as u32 + 2));
        }
        assert_eq!(SourceFile::new("a", "\u{1F600}\nb").advance_utf16(0, 1), 4);
    }

    #[test]
    fn sources_locate_offsets() {
        let (a, b) = (SourceFile::new("a", "ab"), SourceFile::new("b", "c"));
        let s = Sources::new([&a, &b]).expect("small sources");
        assert_eq!(s.locate(1).0.name, "a");
        assert_eq!((s.locate(3).0.name.as_str(), s.locate(3).1), ("b", 0));
    }

    #[test]
    fn lines_follow_dotty() {
        let s = SourceFile::new("t", "a\r\nb\rc\nd");
        assert_eq!((0..=8).map(|o| s.offset_to_line(o)).collect::<Vec<_>>(), [0, 0, 0, 1, 1, 2, 2, 3, 3]);
        assert_eq!(s.column(3), 0);
    }

    #[test]
    fn columns_count_utf16_units() {
        let s = SourceFile::new("t", "a\u{E9}\u{1F600}b");
        assert_eq!([1, 3, 7].map(|o| s.column(o)), [1, 2, 4]);
    }
}
