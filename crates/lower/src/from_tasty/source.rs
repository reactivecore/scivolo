use syntax::source::SourceFile;
use tasty::{FileId, Universe};

/// Makes a stand-in for the source of loaded TASTy file `file`: its path, and lines of spaces as
/// long as those the file records, so that its offsets have their lines and columns; `None` if
/// it records no path or lines.
pub fn stand_in(u: &Universe, file: FileId) -> Option<SourceFile> {
    let (path, lines) = u.file_source(file)?;
    let text: Vec<String> = lines.iter().map(|&n| " ".repeat(n as usize)).collect();
    Some(SourceFile::new(path, text.join("\n")))
}
