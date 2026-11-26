//! The files a link writes into the output directory, listed there so that the next link removes
//! them and never overwrites other files.

use std::collections::BTreeSet;
use std::path::Path;

/// The file in the output directory listing the files of its last link, one per line.
const LISTING: &str = ".scala-js-ld.files";

/// Moves the files the linker wrote to directory `linked` into directory `out`, after removing
/// those of the last link into `out`, of any module kind. Refuses, before changing `out`, when a
/// linked file would overwrite one the last link did not write.
pub fn move_into(linked: &Path, out: &Path) -> Result<(), String> {
    let listing = out.join(LISTING);
    let last: BTreeSet<String> =
        std::fs::read_to_string(&listing).unwrap_or_default().lines().map(str::to_owned).collect();
    let entries = std::fs::read_dir(linked).map_err(|e| format!("reading {}: {e}", linked.display()))?;
    let mut files = BTreeSet::new();
    for entry in entries {
        let name = entry.map_err(|e| format!("reading {}: {e}", linked.display()))?.file_name();
        files.insert(name.to_string_lossy().into_owned());
    }
    let clashes: Vec<&str> =
        files.iter().filter(|f| !last.contains(*f) && out.join(f).exists()).map(String::as_str).collect();
    if !clashes.is_empty() {
        return Err(format!(
            "linking would overwrite {} in {}, which an earlier link did not write; remove or move it",
            clashes.join(", "),
            out.display()
        ));
    }

    for f in &last {
        let path = out.join(f);
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("removing {}: {e}", path.display()))?;
        }
    }
    for f in &files {
        std::fs::rename(linked.join(f), out.join(f)).map_err(|e| format!("moving {f}: {e}"))?;
    }
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    std::fs::write(&listing, names.join("\n") + "\n")
        .map_err(|e| format!("writing {}: {e}", listing.display()))
}
