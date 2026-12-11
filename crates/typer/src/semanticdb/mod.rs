// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Tools.scala
//   compiler/src/dotty/tools/dotc/semanticdb/internal/MD5.scala
//   compiler/src/dotty/tools/dotc/util/SourceFile.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/TextDocument.scala

//! The SemanticDB files of the sources (dotty's `ExtractSemanticDB`).

mod diagnostics;
mod extractor;
mod infos;
mod occurrences;
mod overloads;
mod proto;
mod scopes;
mod settings;
mod signatures;
mod symbols;
mod types;

use md5::{Digest, Md5};
use proto::Message;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use syntax::diag::{Diagnostic, Diagnostics};
use syntax::source::{SourceFile, Sources};

pub use diagnostics::by_source as diagnostics_by_source;
pub use extractor::extract;
pub use occurrences::{Occurrences, Range, SymbolOccurrence};
pub use settings::Settings;
pub use symbols::{SymbolNames, global_name, is_global};

/// The `Schema` of the documents dotty writes, `SEMANTICDB4`.
const SEMANTICDB4: i32 = 4;

/// The `Language` of Scala sources.
const SCALA: i32 = 1;

/// The field number of `TextDocuments.documents`.
const DOCUMENTS: u32 = 1;

/// The field numbers of `TextDocument`'s fields.
mod field {
    pub const SCHEMA: u32 = 1;
    pub const URI: u32 = 2;
    pub const TEXT: u32 = 3;
    pub const SYMBOLS: u32 = 5;
    pub const OCCURRENCES: u32 = 6;
    pub const DIAGNOSTICS: u32 = 7;
    pub const LANGUAGE: u32 = 10;
    pub const MD5: u32 = 11;
    pub const SYNTHETICS: u32 = 12;
}

/// The SemanticDB document of a source file.
pub struct TextDocument {
    /// The source's path relative to the source root, as a URI.
    uri: String,
    /// The source text if asked for, else empty.
    text: String,
    /// The MD5 of the source text in upper-case hex digits.
    md5: String,
    found: Occurrences,
    /// The encoded `Diagnostic` messages.
    diagnostics: Vec<Message>,
}

impl TextDocument {
    /// Extracts the document of `source`, whose name is its path from the working directory, with
    /// the symbol informations, occurrences and synthetics `found` and the diagnostics `warnings`
    /// of `diagnostics_by_source`, as `settings` ask (dotty's `ExtractSemanticDB.write` and
    /// `appendDiagnostics`).
    pub fn of(
        source: &SourceFile,
        found: Occurrences,
        warnings: &[Diagnostic],
        settings: &Settings,
    ) -> TextDocument {
        let relative = relative_path(&source.name, &settings.sourceroot);
        let uri =
            relative.split('/').filter(|p| !p.is_empty()).map(uri_path_part).collect::<Vec<_>>().join("/");
        let text = if settings.text { source.text.clone() } else { String::new() };
        let md5 = Md5::digest(source.text.as_bytes()).iter().map(|b| format!("{b:02X}")).collect();
        let diagnostics = warnings.iter().map(|d| diagnostics::message(d, source)).collect();
        TextDocument { uri, text, md5, found, diagnostics }
    }

    /// Encodes the `TextDocuments` of this document alone, the content of its file.
    pub fn bytes(&self) -> Vec<u8> {
        let mut doc = Message::default();
        doc.enumeration(field::SCHEMA, SEMANTICDB4);
        doc.string(field::URI, &self.uri);
        doc.string(field::TEXT, &self.text);
        self.found.symbols.iter().for_each(|s| doc.message(field::SYMBOLS, &s.message()));
        self.found.items.iter().for_each(|o| doc.message(field::OCCURRENCES, &o.message()));
        self.diagnostics.iter().for_each(|d| doc.message(field::DIAGNOSTICS, d));
        doc.enumeration(field::LANGUAGE, SCALA);
        doc.string(field::MD5, &self.md5);
        self.found.synthetics.iter().for_each(|s| doc.message(field::SYNTHETICS, s));
        let mut docs = Message::default();
        docs.message(DOCUMENTS, &doc);
        docs.into_bytes()
    }
}

/// Determines the SemanticDB file of the source named `name`, its path from the working
/// directory, under directory `out` unless `settings` name a target (dotty's `semanticdbPath`):
/// `META-INF/semanticdb/` and its path relative to the source root with `.semanticdb` appended;
/// for a source outside the source root, its name as given in place of that path.
pub fn file_path(name: &str, settings: &Settings, out: &Path) -> PathBuf {
    let base = absolute(settings.target.as_deref().unwrap_or(out));
    let mut path =
        OsString::from(base.join("META-INF/semanticdb").join(relative_path(name, &settings.sourceroot)));
    path.push(".semanticdb");
    PathBuf::from(path)
}

/// Writes the SemanticDB file of each of `sources` but those named in `left_out` with its
/// occurrences, the last of `found` named after it, and its diagnostics among the run's shown
/// `warnings`, as `settings` ask, under the output directory `out` unless they name a target;
/// none into a jar `out` (dotty's `ExtractSemanticDB` and `AppendDiagnostics`).
pub fn write(
    sources: &[SourceFile],
    left_out: &[&str],
    (mut found, warnings): (Vec<Occurrences>, &Diagnostics),
    settings: &Settings,
    out: &Path,
) -> Result<(), String> {
    if settings.target.is_none() && out.extension().is_some_and(|e| e == "jar") {
        return Ok(());
    }
    let diagnostics = diagnostics_by_source(warnings, &Sources::new(sources)?);
    for (source, diagnostics) in sources.iter().zip(&diagnostics) {
        if left_out.contains(&source.name.as_str()) {
            continue;
        }
        let last = found.iter().rposition(|o| o.file == source.name);
        let occurrences = last.map(|i| std::mem::take(&mut found[i])).unwrap_or_default();
        let path = file_path(&source.name, settings, out);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("creating {dir:?}: {e}"))?;
        }
        let bytes = TextDocument::of(source, occurrences, diagnostics, settings).bytes();
        std::fs::write(&path, bytes).map_err(|e| format!("writing {path:?}: {e}"))?;
    }
    Ok(())
}

/// Determines the path of source `name` relative to directory `root`, with `/` between its parts,
/// or `name` if it lies outside `root` (dotty's `SourceFile.relativePath`).
fn relative_path(name: &str, root: &Path) -> String {
    let path = absolute(Path::new(name));
    let parts = |p: &Path| p.iter().map(|c| c.to_string_lossy().into_owned()).collect::<Vec<_>>();
    match path.strip_prefix(absolute(root)) {
        Ok(relative) => parts(relative).join("/"),
        Err(_) => name.to_owned(),
    }
}

/// Determines `path` from the root, without `.` and `..` parts (Java's `toAbsolutePath.normalize`).
fn absolute(path: &Path) -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    let mut normal = PathBuf::new();
    for part in cwd.join(path).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => _ = normal.pop(),
            other => normal.push(other),
        }
    }
    normal
}

/// Quotes the characters of path part `part` that a URI path does not allow as `%XX` per byte of
/// their UTF-8, as `java.net.URI` does (dotty's `Tools.mkURIstring`).
fn uri_path_part(part: &str) -> String {
    let allowed = |c: char| {
        !c.is_ascii() && !c.is_control() && !c.is_whitespace()
            || c.is_ascii_alphanumeric()
            || "_-!.~'()*,;:$&+=@".contains(c)
    };
    let mut out = String::new();
    for c in part.chars() {
        match allowed(c) {
            true => out.push(c),
            false => c.encode_utf8(&mut [0; 4]).bytes().for_each(|b| out.push_str(&format!("%{b:02X}"))),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::uri_path_part;

    #[test]
    fn quotes_what_a_uri_path_does_not_allow() {
        assert_eq!(uri_path_part("Ä#%[1] x:y.scala"), "Ä%23%25%5B1%5D%20x:y.scala");
    }
}
