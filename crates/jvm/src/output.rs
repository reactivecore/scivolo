//! The class and TASTy files of a run, written into a directory or jar.

use jvmgen::ClassBytes;
use std::path::Path;

/// Writes `entries` into the jar or directory `out`, the jar's manifest naming `main_class`.
pub fn write(out: &Path, entries: &[(String, &[u8])], main_class: Option<&str>) -> Result<(), String> {
    if out.extension().is_some_and(|e| e == "jar") {
        return jvmgen::jar::write(out, entries, main_class).map_err(|e| format!("writing {out:?}: {e}"));
    }
    for &(ref name, bytes) in entries {
        let path = out.join(name);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("creating {dir:?}: {e}"))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("writing {path:?}: {e}"))?;
    }
    Ok(())
}

/// Determines the class and TASTy files of `classes`, each its path from the output root and its
/// bytes.
pub fn entries(classes: &[ClassBytes]) -> Vec<(String, &[u8])> {
    let class_files = classes.iter().map(|c| (format!("{}.class", c.name), &c.bytes[..]));
    let tasty = classes.iter().filter_map(|c| Some((format!("{}.tasty", c.name), &c.tasty.as_ref()?[..])));
    class_files.chain(tasty).collect()
}
