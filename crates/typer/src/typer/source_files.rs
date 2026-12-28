use rustc_hash::FxHashSet;
use syntax::config::Config;
use syntax::source::{Offset, SourceFile};

/// The source files of the unit being typed: where each starts, its settings, its path and its
/// text, and the one whose settings are in use.
#[derive(Default)]
pub struct SourceFiles {
    /// The offset each source file of the unit starts at, after the first, which starts at 0.
    pub starts: Vec<Offset>,
    /// The settings of each source file of a unit of several, none for a unit of one.
    pub cfgs: Vec<Config>,
    /// The path of each source file of the unit, if known.
    pub names: Vec<String>,
    /// The source files of the unit, each at its offset among the sources, if known.
    pub sources: Vec<(SourceFile, Offset)>,
    /// The index of the source file whose settings are in use.
    pub current: usize,
    /// The files whose members' bodies are left out (`stubbed_bodies`), in increasing order.
    pub stubbed: Vec<usize>,
    /// Whether typing asked something the left-out bodies may answer (`java_children`).
    pub needs_all_bodies: bool,
    /// The files that write capture syntax (`record_capture_syntax`), once recorded.
    pub capture_syntax: Option<FxHashSet<usize>>,
}

impl SourceFiles {
    /// Determines the index of the source file that offset `at` lies in.
    pub fn file_at(&self, at: Offset) -> usize {
        self.starts.partition_point(|&s| s <= at)
    }

    /// Determines whether another process compiles file `file`, whose members' bodies are left out.
    pub fn is_left_out(&self, file: usize) -> bool {
        self.stubbed.binary_search(&file).is_ok()
    }

    /// Determines the offset source file `file` starts at.
    pub fn start(&self, file: usize) -> Offset {
        file.checked_sub(1).map_or(0, |f| self.starts[f])
    }

    /// Determines the offset in file `to` with as many UTF-16 units before it as `at` has in file
    /// `from`, the end of `to` if it is shorter.
    pub fn same_position(&self, at: Offset, from: usize, to: usize) -> Offset {
        let (at, start) = (at - self.start(from), self.start(to));
        let (Some((source, _)), Some((target, _))) = (self.sources.get(from), self.sources.get(to)) else {
            return self.starts.get(to).map_or(start + at, |&next| (start + at).min(next - 1));
        };
        let units = source.text.get(..at as usize).map_or(at as usize, |t| t.encode_utf16().count());

        let mut before = 0;
        let mut ends = target.text.char_indices().map(|(i, c)| {
            let reached = before >= units;
            before += c.len_utf16();
            (i, reached)
        });
        let offset = ends.find(|&(_, reached)| reached).map_or(target.text.len(), |(i, _)| i);
        start + offset as Offset
    }
}
