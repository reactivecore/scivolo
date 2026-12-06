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
}
