//! A Scala.js backend: Scala.js IR from the lowered trees, beside the JVM backend's class files
//! and TASTy (ADR 0129).

mod codegen;
pub mod link;

use lower::output::Pickles;
use lower::{Lower, Result};
use typer::tpd::TNodeId;

/// A file `scivolo-js` writes: its path from the output directory and its bytes.
pub struct Output {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Generates the files of lowered unit `root`, `pickles` the TASTy of its top-level classes: the
/// Scala.js IR of each class, then the class files and TASTy of the JVM backend (dotty's
/// `GenSJSIR`, then `GenBCode`).
pub fn unit(l: &mut Lower, root: TNodeId, pickles: Pickles) -> Result<Vec<Output>> {
    let mut out = codegen::unit(l, root)?;
    for c in jvmgen::unit(l, root, pickles)? {
        if let Some(tasty) = c.tasty {
            out.push(Output { path: format!("{}.tasty", c.name), bytes: tasty });
        }
        out.push(Output { path: format!("{}.class", c.name), bytes: c.bytes });
    }
    Ok(out)
}
