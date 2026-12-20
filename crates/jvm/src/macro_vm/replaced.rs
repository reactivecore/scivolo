//! Classes of the run whose older versions the macro VM has loaded from the class path.

use std::path::Path;
use vm::Vm;

/// Says why a second run is refused once the macro VM has loaded the class path's older version of
/// a class the first run compiled.
const REPLACED: &str = "unsupported: macros of the run after macros of the class path that load an older version \
                        of them (compile the files of those macros too, or into an empty directory):";

/// Refuses a run after which `vm` would run the class path's version of a class or object whose
/// TASTy file directory `dir` of the earlier runs has, as it has loaded that version.
pub fn refuse_replaced(vm: &Vm, dir: &Path) -> Result<(), String> {
    let has_tasty = |top: &&str| {
        let class = top.strip_suffix('$').unwrap_or(top).replace('.', "/");
        dir.join(format!("{class}.tasty")).is_file()
    };
    match vm.world.loaded_class_path_tops().filter(has_tasty).min() {
        Some(top) => Err(format!("{REPLACED} {top}")),
        None => Ok(()),
    }
}
