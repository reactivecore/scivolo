//! Compiles a `.scala` or `.sc` file to NIR, cached by path (a script also by the path given),
//! content, options, quirks, versions and the classpath entries' paths, sizes and times.

use crate::frontend::{self, Refused};
use libimage::{Image, cache};
use libs::deps::Libraries;
use libs::{BUILD, NATIVE, SCALA, cache_dir};
use lower::directives::directives;
use lower::script::is_script;
use macros::{Settings, VmMacros};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use vm::{Quirks, Vm};

/// Whether `arg` names a source file to compile rather than a main class.
pub fn is_source(arg: &str) -> bool {
    arg.ends_with(".scala") || arg.ends_with(".sc")
}

/// Returns the dependencies and repositories the `//> using` directives of file `source` name,
/// a directory relative to the file's; none if it is no source file or unreadable, or a
/// directive is refused.
pub fn using_libraries(source: &str) -> Libraries {
    let mut libraries = Libraries::default();
    let text = match is_source(source) {
        true => std::fs::read_to_string(source).unwrap_or_default(),
        false => String::new(),
    };
    if let Ok(d) = directives(&text, SCALA) {
        let deps: Vec<String> = d.deps.iter().map(|&(_, d)| d.to_owned()).collect();
        let repositories: Vec<String> = d.repositories.iter().map(|&r| r.to_owned()).collect();
        libraries.add(&deps, &repositories, Path::new(source).parent().unwrap_or(Path::new("")));
    }
    libraries
}

/// The NIR directory of `source`, compiled with compiler options `options` against classpath
/// `cp`, and its main class: `chosen`, else the only one. The frontend reads the library's
/// TASTy from `image` and runs macros in `vm` with quirks `quirks` on.
pub fn main_of(
    source: &str,
    chosen: Option<String>,
    (image, cp): (Option<&'static Image>, &[PathBuf]),
    options: (&[String], Quirks),
    vm: &mut Vm,
) -> Result<(PathBuf, String), String> {
    let (classes, mains) = compile(source, (image, cp), options, vm)?;
    Ok((classes, pick(source, &mains, chosen)?))
}

fn pick(source: &str, mains: &[String], chosen: Option<String>) -> Result<String, String> {
    let list = mains.join(", ");
    match chosen {
        Some(c) if mains.contains(&c) => Ok(c),
        Some(c) => Err(format!("{source}: no main class {c}; it has {list}")),
        None if mains.len() == 1 => Ok(mains[0].clone()),
        None => Err(format!("{source}: several main classes, choose one with --main: {list}")),
    }
}

/// The NIR directory and main classes of `source`, compiled first unless cached. A compile
/// goes to a directory of its own, renamed into place when complete.
fn compile(
    file: &str,
    (image, cp): (Option<&'static Image>, &[PathBuf]),
    (options, quirks): (&[String], Quirks),
    vm: &mut Vm,
) -> Result<(PathBuf, Vec<String>), String> {
    let source = Path::new(file).canonicalize().map_err(|e| format!("{file}: {e}"))?;
    let text = std::fs::read(&source).map_err(|e| format!("{file}: {e}"))?;
    let mut h = DefaultHasher::new();
    let script_path = is_script(&source).then_some(file);
    (script_path, &source, &text, options, quirks, BUILD, SCALA, NATIVE).hash(&mut h);
    for entry in cp {
        let meta = std::fs::metadata(entry).ok();
        (entry.canonicalize().ok(), meta.as_ref().map(|m| (m.len(), m.modified().ok()))).hash(&mut h);
    }
    let scripts = cache_dir().join("scripts");
    let dir = scripts.join(format!("{:016x}", h.finish()));
    cache::touch(&dir);
    if let Some(cached) = cached(&dir) {
        return Ok(cached);
    }
    if cache::prune_due(&scripts) {
        cache::prune(&scripts, cache::UNUSED, cache::is_key);
        cache::prune(&scripts, cache::ABANDONED, |n| cache::is_staging(n, "", "."));
    }
    let staging = dir.with_extension(std::process::id().to_string());
    let mut runner =
        VmMacros { vm, sources: Vec::new(), settings: Settings { quirks, ..Settings::default() } };
    let built = build((file, &text), options, image, &mut runner, &staging);
    if built.is_ok() && std::fs::rename(&staging, &dir).is_ok() {
        return cached(&dir).ok_or_else(|| format!("{}: unreadable", dir.display()));
    }
    let _ = std::fs::remove_dir_all(&staging);
    built?;
    cached(&dir).ok_or_else(|| format!("{}: incomplete; remove it", dir.display()))
}

/// The classes directory and main classes of a complete cache entry.
fn cached(dir: &Path) -> Option<(PathBuf, Vec<String>)> {
    let mains = std::fs::read_to_string(dir.join("main")).ok()?;
    Some((dir.join("classes"), mains.lines().map(str::to_owned).collect()))
}

/// Compiles the file named `file` on the command line and holding `text` with compiler options
/// `options` into `out`/`classes` and lists its main classes in `out`/`main`; prints the errors
/// of one that does not compile.
fn build(
    (file, text): (&str, &[u8]),
    options: &[String],
    image: Option<&'static Image>,
    macros: &mut VmMacros<'_>,
    out: &Path,
) -> Result<(), String> {
    let compiled = frontend::compile((file, text), image, &out.join("classes"), options, macros);
    let mut mains = compiled.map_err(|Refused { why, errors }| {
        errors.iter().for_each(|line| eprintln!("{line}"));
        format!("{file}: {why}")
    })?;
    if mains.is_empty() {
        return Err(format!("{file}: no main method"));
    }
    mains.sort();
    std::fs::write(out.join("main"), mains.join("\n")).map_err(|e| format!("{}: {e}", out.display()))
}

#[cfg(test)]
mod tests {
    use super::pick;

    #[test]
    fn picks_the_only_or_the_chosen_main() {
        let mains = ["one".to_owned(), "two".to_owned()];
        assert_eq!(pick("f", &mains[..1], None), Ok("one".to_owned()));
        assert_eq!(pick("f", &mains, Some("two".to_owned())), Ok("two".to_owned()));
        assert!(pick("f", &mains, None).unwrap_err().contains("--main"));
        assert!(pick("f", &mains, Some("three".to_owned())).is_err());
    }
}
