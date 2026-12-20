//! Classes of the run whose older versions the macro VM has loaded from the class path.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use vm::Vm;

/// Says why a later run is refused once the macro VM has loaded the class path's older version of
/// a class an earlier run compiled and cannot replace it (`Vm::replace_class_path_tops`).
const REPLACED: &str = "unsupported: macros of the run after macros of the class path that load an older version \
                        of them (compile the files of those macros too, or into an empty directory):";

/// The TASTy files of the earlier runs, each the version the macro VM loads from then on.
#[derive(Default)]
pub struct EarlierTasty(HashSet<PathBuf>);

impl EarlierTasty {
    /// Adds the TASTy files of directory `dir` of the earlier runs; `vm`, if it has started, loads
    /// the classes of the new ones from there, also where it has loaded the class path's version.
    /// Refuses where the VM does.
    pub fn add(&mut self, dir: &Path, vm: Option<&mut Vm>) -> Result<(), String> {
        let added: HashSet<PathBuf> = tasty_files(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let added: HashSet<PathBuf> = added.difference(&self.0).cloned().collect();
        let tops = vm.iter().flat_map(|vm| vm.world.loaded_class_path_tops());
        let mut stale: Vec<String> =
            tops.filter(|top| is_defined_in(top, dir, &added)).map(str::to_owned).collect();
        stale.sort();
        self.0.extend(added);
        match vm {
            Some(vm) if !stale.is_empty() => {
                vm.replace_class_path_tops(&stale).map_err(|why| format!("{REPLACED} {why}"))
            }
            _ => Ok(()),
        }
    }
}

/// Lists the TASTy files under directory `dir`.
fn tasty_files(dir: &Path) -> std::io::Result<HashSet<PathBuf>> {
    let (mut found, mut dirs) = (HashSet::new(), vec![dir.to_owned()]);
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "tasty") {
                found.insert(path);
            }
        }
    }
    Ok(found)
}

/// Determines whether `files` has the TASTy file in directory `dir` of the top-level class or
/// object around the class of NIR name `top`, e.g. `p/M.tasty` for `p.M$Inner$`.
fn is_defined_in(top: &str, dir: &Path, files: &HashSet<PathBuf>) -> bool {
    let path = top.replace('.', "/");
    let around = path.match_indices('$').map(|(at, _)| &path[..at]);
    around.chain([&path[..]]).any(|class| files.contains(&dir.join(format!("{class}.tasty"))))
}
