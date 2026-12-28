//! Classes of the run whose older versions the macro VM has loaded from the class path.

use std::collections::HashSet;
use std::path::Path;
use vm::{Vm, is_defined_in};

/// Says why a later run is refused once the macro VM has loaded the class path's older version of
/// a class an earlier run compiled and cannot replace it (`Vm::replace_class_path_tops`).
const REPLACED: &str = "unsupported: macros of the run after macros of the class path that load an older version \
                        of them (compile the files of those macros too, or into an empty directory):";

/// The top-level classes and objects (`p.M`) of the earlier runs' TASTy files, each the version the
/// macro VM loads from then on.
#[derive(Default)]
pub struct EarlierTasty(pub HashSet<String>);

impl EarlierTasty {
    /// Adds the TASTy files of directory `dir` of the earlier runs; `vm`, if it has started, loads
    /// the classes of the new ones from there, also where it has loaded the class path's version.
    /// The VM also loads the classes of the TASTy files `outdated` anew (`LazyVm::wanting`). Refuses
    /// where the VM does.
    pub fn add(&mut self, dir: &Path, outdated: &HashSet<String>, vm: Option<&mut Vm>) -> Result<(), String> {
        let added = tasty_tops(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let added: HashSet<String> = added.difference(&self.0).cloned().collect();
        let tops = vm.iter().flat_map(|vm| vm.world.loaded_class_path_tops());
        let anew = |top: &&str| is_defined_in(top, &added) || is_defined_in(top, outdated);
        let mut stale: Vec<String> = tops.filter(anew).map(str::to_owned).collect();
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

/// Lists the top-level classes and objects of the TASTy files under directory `root`.
fn tasty_tops(root: &Path) -> std::io::Result<HashSet<String>> {
    let (mut found, mut dirs) = (HashSet::new(), vec![root.to_owned()]);
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "tasty")
                && let Ok(class) = path.with_extension("").strip_prefix(root)
            {
                let segments: Vec<_> = class.iter().map(|s| s.to_string_lossy()).collect();
                found.insert(segments.join("."));
            }
        }
    }
    Ok(found)
}
