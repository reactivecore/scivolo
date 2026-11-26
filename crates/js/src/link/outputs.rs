//! The files a link writes into the output directory, listed there so that the next link removes
//! them and never overwrites other files.

use std::collections::BTreeSet;
use std::path::{Component, Path};

/// The file in the output directory listing the files of its last link, one per line.
const LISTING: &str = ".scala-js-ld.files";

/// Moves the files the linker wrote to directory `linked` into directory `out`, after removing
/// those of the last link into `out`, of any module kind. The listing's entries other than plain
/// file names of `out` are ignored. Refuses, before changing `out`, when a linked file would
/// overwrite one the last link did not write.
pub fn move_into(linked: &Path, out: &Path) -> Result<(), String> {
    let listing = out.join(LISTING);
    let text = std::fs::read_to_string(&listing).unwrap_or_default();
    let last: BTreeSet<&str> = text.lines().filter(|f| is_file_name(f)).collect();
    let entries = std::fs::read_dir(linked).map_err(|e| format!("reading {}: {e}", linked.display()))?;
    let mut files = BTreeSet::new();
    for entry in entries {
        let name = entry.map_err(|e| format!("reading {}: {e}", linked.display()))?.file_name();
        files.insert(name.to_string_lossy().into_owned());
    }
    let clashes: Vec<&str> =
        files.iter().map(String::as_str).filter(|f| !last.contains(f) && present(&out.join(f))).collect();
    if !clashes.is_empty() {
        return Err(format!(
            "linking would overwrite {} in {}, which an earlier link did not write; remove or move it",
            clashes.join(", "),
            out.display()
        ));
    }

    for f in &last {
        let path = out.join(f);
        if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.is_dir()) {
            std::fs::remove_file(&path).map_err(|e| format!("removing {}: {e}", path.display()))?;
        }
    }
    let names: String = files.iter().map(|f| format!("{f}\n")).collect();
    std::fs::write(&listing, names).map_err(|e| format!("writing {}: {e}", listing.display()))?;
    for f in &files {
        std::fs::rename(linked.join(f), out.join(f)).map_err(|e| format!("moving {f}: {e}"))?;
    }
    Ok(())
}

/// Tells whether `f` names a file directly in a directory, other than the listing.
fn is_file_name(f: &str) -> bool {
    let mut parts = Path::new(f).components();
    f != LISTING && matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None))
}

/// Tells whether `path` exists, as a dangling symbolic link too.
fn present(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dirs(name: &str) -> (PathBuf, PathBuf) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/js-test/outputs").join(name);
        let _ = std::fs::remove_dir_all(&root);
        let (linked, out) = (root.join("linked"), root.join("out"));
        std::fs::create_dir_all(&linked).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        (linked, out)
    }

    /// A listing naming files outside the output directory, the directory itself or the listing
    /// removes none of them.
    #[test]
    fn listed_paths_outside_the_directory_stay() {
        let (linked, out) = dirs("outside");
        let victim = out.parent().unwrap().join("victim.txt");
        std::fs::write(&victim, "keep").unwrap();
        let listing = format!("../victim.txt\n{}\n\n.\n{LISTING}\nsub/../../victim.txt\n", victim.display());
        std::fs::write(out.join(LISTING), listing).unwrap();
        std::fs::write(linked.join("main.js"), "linked").unwrap();

        move_into(&linked, &out).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
        assert_eq!(std::fs::read_to_string(out.join("main.js")).unwrap(), "linked");
        assert_eq!(std::fs::read_to_string(out.join(LISTING)).unwrap(), "main.js\n");
    }

    /// A link that writes no file leaves a listing the next link reads without error.
    #[test]
    fn empty_links_list_nothing() {
        let (linked, out) = dirs("empty");
        move_into(&linked, &out).unwrap();
        std::fs::write(linked.join("main.js"), "linked").unwrap();
        move_into(&linked, &out).unwrap();
        assert!(out.join("main.js").exists());
    }
}
