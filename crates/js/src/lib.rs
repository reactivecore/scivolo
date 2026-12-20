//! A Scala.js backend: Scala.js IR from the lowered trees, beside the JVM backend's class files
//! and TASTy (ADR 0129).

mod codegen;
pub mod link;
pub mod settings;

use jvmgen::ClassBytes;
use lower::output::Pickles;
use lower::{Lower, Result};
use settings::Settings;
use typer::tpd::TNodeId;

/// A file `scivolo-js` writes: its path from the output directory and its bytes.
pub struct Output {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// The files of a lowered unit: the Scala.js IR of its classes, then the JVM backend's classes.
#[derive(Default)]
pub struct Unit {
    pub ir: Vec<Output>,
    pub classes: Vec<ClassBytes>,
}

impl jvmgen::suspended::Output for Unit {
    fn is_empty(&self) -> bool {
        self.classes.is_empty()
    }

    fn include(&mut self, later: Self) {
        self.ir.extend(later.ir);
        self.classes.extend(later.classes);
    }

    /// Lists the files to write, each by its path from the output directory: the Scala.js IR,
    /// then each class's TASTy and class file.
    fn files(&self) -> Vec<(String, &[u8])> {
        let ir = self.ir.iter().map(|f| (f.path.clone(), &f.bytes[..]));
        let classes = self.classes.iter().flat_map(|c| {
            let tasty = c.tasty.as_ref().map(|t| (format!("{}.tasty", c.name), &t[..]));
            tasty.into_iter().chain([(format!("{}.class", c.name), &c.bytes[..])])
        });
        ir.chain(classes).collect()
    }
}

/// Generates the files of lowered unit `root`, `pickles` the TASTy of its top-level classes: the
/// Scala.js IR of each class, then the class files and TASTy of the JVM backend (dotty's
/// `GenSJSIR`, then `GenBCode`), with what sbt's Zinc knows of each class under `zinc`.
pub fn unit(l: &mut Lower, root: TNodeId, pickles: Pickles, zinc: bool, settings: &Settings) -> Result<Unit> {
    let ir = codegen::unit(l, root, settings)?;
    let classes =
        if zinc { jvmgen::unit_for_zinc(l, root, pickles)? } else { jvmgen::unit(l, root, pickles)? };
    Ok(Unit { ir, classes })
}
