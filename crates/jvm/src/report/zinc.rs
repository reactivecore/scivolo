//! The records of what sbt's Zinc learns of a run's dependencies and API hashes.

use super::{NAMES, Run, record};
use crate::ApiKind;
use typer::sbt::ClassHashes;

/// Writes the `dep`, `binary` and `use` records of the run.
pub fn dependencies(out: &mut String, run: &Run) {
    let (deps, entries) = run.deps;
    for d in &deps.classes {
        record(out, &["dep", &d.from, d.context.zinc_name(), &d.on]);
    }
    for d in &deps.binaries {
        let entry = d.origin.as_ref().map_or_else(String::new, |(entry, file)| {
            let path = &entries[*entry];
            let class_file = |f: &str| format!("{f}.class");
            match path.is_dir() {
                true if run.named_by_tasty => path.join(file),
                true => path.join(file.strip_suffix(".tasty").map_or_else(|| file.clone(), class_file)),
                false => path.clone(),
            }
            .to_string_lossy()
            .into_owned()
        });
        record(out, &["binary", run.given[d.source], &d.from, d.context.zinc_name(), &d.binary, &entry]);
    }
    for u in &deps.used {
        let scopes = if u.sealed { ["Default", "PatMatTarget"].join(NAMES) } else { "Default".to_owned() };
        record(out, &["use", &u.class, &u.name, &scopes]);
    }
}

/// The hashes of class `name` of kind `kind` among those of the run.
pub fn hashes<'a>(run: &Run<'a>, name: &str, kind: ApiKind) -> Option<&'a ClassHashes> {
    let module = kind == ApiKind::Module;
    run.deps.0.apis.iter().find(|h| h.name == name && h.module == module)
}

/// The fields the `api` record of a class with hashes `h` ends with.
pub fn api_fields(h: Option<&ClassHashes>) -> [String; 3] {
    match h {
        Some(h) => [hex(h.shell), hex(h.private), h.has_macro.to_string()],
        None => Default::default(),
    }
}

/// Writes the `name` records of the class with hashes `h`.
pub fn names(out: &mut String, h: Option<&ClassHashes>) {
    for n in h.iter().flat_map(|h| &h.names) {
        let scope = if n.implicit { "Implicit" } else { "Default" };
        record(out, &["name", &n.name, scope, &hex(n.hash)]);
    }
}

/// `h` as 16 hexadecimal digits.
fn hex(h: u64) -> String {
    format!("{h:016x}")
}
