//! Scala sources to NIR through the own frontend, typed together as one unit, cached by the
//! sources, their options, the library jars and the build.

use crate::R;
use libimage::{Image, cache};
use libs::deps::Libraries;
use libs::{BUILD, NATIVE, SCALA, cache_dir};
use lower::directives::without_header;
use lower::driver;
use macros::{Settings, VmMacros};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use syntax::source::{SourceFile, Sources};

/// Source files read, with the compiler options, libraries and linker options of their
/// `//> using` directives; and the quirks its macros run with.
pub struct Unit {
    files: Vec<SourceFile>,
    /// The directory the files are named relative to, if not the working directory.
    root: Option<PathBuf>,
    options: Vec<String>,
    pub libraries: Libraries,
    pub linking: Vec<String>,
    pub quirks: vm::Quirks,
}

/// Reads `paths`, each named by its path as given or relative to `root`, with the shebang line
/// blanked, or the first directive the own frontend does not honour. A repository directory is
/// relative to its file's.
pub fn read(paths: &[PathBuf], root: Option<&Path>) -> R<Unit> {
    let working = |r: &Path| r.canonicalize().ok() == Path::new(".").canonicalize().ok();
    let mut unit = Unit {
        files: Vec::new(),
        root: root.filter(|r| !working(r)).map(Path::to_owned),
        options: Vec::new(),
        libraries: Libraries::default(),
        linking: Vec::new(),
        quirks: Default::default(),
    };
    for path in paths {
        let named = match root {
            Some(r) => path
                .strip_prefix(r)
                .map_err(|_| format!("{} is not under {}", path.display(), r.display()))?,
            None => path,
        };
        let name = named.to_string_lossy().into_owned();
        let text = std::fs::read_to_string(path).map_err(|e| format!("{name}: {e}"))?;
        let lower::directives::Directives { options, deps, repositories, linking } =
            driver::directives(&text).map_err(|e| format!("{name}: {e}"))?;
        unit.options.extend(options.into_iter().map(str::to_owned));
        unit.linking.extend(linking.into_iter().map(str::to_owned));
        let deps: Vec<String> = deps.into_iter().map(|(_, d)| d.to_owned()).collect();
        let repositories: Vec<String> = repositories.into_iter().map(str::to_owned).collect();
        unit.libraries.add(&deps, &repositories, path.parent().unwrap_or(Path::new("")));
        unit.files.push(SourceFile::new(name, without_header(&text)));
    }
    Ok(unit)
}

/// The NIR directory of `unit`, typed against `image` of the library jars `jars`, and its main
/// classes, compiled unless cached. A compile goes to a directory of its own, renamed into
/// place when complete. Warns that `-Xsemanticdb` writes nothing without `-d`.
pub fn compile(unit: &Unit, jars: &[PathBuf], image: &'static Image) -> R<(PathBuf, Vec<String>)> {
    let options: Vec<&str> = unit.options.iter().map(String::as_str).collect();
    if matches!(typer::semanticdb::Settings::extract(&options), Ok((Some(_), _))) {
        eprintln!("warning: scivolo-aot writes SemanticDB files only with -d; -Xsemanticdb is ignored");
    }
    let units = cache_dir().join("aot-units");
    let dir = units.join(format!("{:016x}", key(unit, jars)));
    cache::touch(&dir);
    if let Some(hit) = cached(&dir) {
        return Ok(hit);
    }
    if cache::prune_due(&units) {
        cache::prune(&units, cache::UNUSED, cache::is_key);
        cache::prune(&units, cache::ABANDONED, |n| cache::is_staging(n, "", "."));
    }
    let staging = dir.with_extension(std::process::id().to_string());
    let built = build(unit, image, &staging.join("classes"), false).and_then(|mains| {
        std::fs::write(staging.join("main"), mains.join("\n"))
            .map_err(|e| format!("{}: {e}", staging.display()))
    });
    if built.is_ok() && std::fs::rename(&staging, &dir).is_ok() {
        return cached(&dir).ok_or_else(|| format!("{}: unreadable", dir.display()));
    }
    let _ = std::fs::remove_dir_all(&staging);
    built?;
    cached(&dir).ok_or_else(|| format!("{}: incomplete; remove it", dir.display()))
}

/// Compiles `unit` against `image` into the NIR directory `classes`, uncached, with the
/// SemanticDB files its `-Xsemanticdb` asks for.
pub fn compile_into(unit: &Unit, image: &'static Image, classes: &Path) -> R<()> {
    build(unit, image, classes, true).map(drop)
}

/// The cache key of `unit` compiled against `jars`.
// Temporary until #115 (per-file NIR reuse): one key for all sources, so a change to one
// recompiles all.
fn key(unit: &Unit, jars: &[PathBuf]) -> u64 {
    let mut h = DefaultHasher::new();
    (BUILD, SCALA, NATIVE, &unit.options, unit.quirks).hash(&mut h);
    for f in &unit.files {
        let path = Path::new(&f.name);
        (path.canonicalize().unwrap_or_else(|_| path.to_owned()), &f.name, &f.text).hash(&mut h);
    }
    for jar in jars {
        let meta = std::fs::metadata(jar).ok();
        (jar, meta.as_ref().map(|m| m.len()), meta.and_then(|m| m.modified().ok())).hash(&mut h);
    }
    h.finish()
}

/// The classes directory and main classes of a complete cache entry.
fn cached(dir: &Path) -> Option<(PathBuf, Vec<String>)> {
    let mains = std::fs::read_to_string(dir.join("main")).ok()?;
    Some((dir.join("classes"), mains.lines().map(str::to_owned).collect()))
}

/// Writes the NIR files of `unit` under `classes` and returns their main classes, sorted; its
/// macro calls run in a VM over `image`. Writes the SemanticDB files `-Xsemanticdb` asks for if
/// `semanticdb`; refuses them for sources named relative to a directory other than the working
/// directory.
fn build(unit: &Unit, image: &'static Image, classes: &Path, semanticdb: bool) -> R<Vec<String>> {
    let options: Vec<&str> = unit.options.iter().map(String::as_str).collect();
    let checked = driver::checked_options_to_run(&options)?;
    let semanticdb = checked.semanticdb.as_ref().filter(|_| semanticdb);
    if let (Some(_), Some(root)) = (semanticdb, &unit.root) {
        return Err(format!(
            "the own frontend does not support -Xsemanticdb with --sourceroot {}",
            root.display()
        ));
    }
    let (mut cfg, settings) = (checked.config, Settings { quirks: unit.quirks, ..checked.macros.clone() });
    cfg.semanticdb = semanticdb.is_some();
    let classpath = vm::Classpath::with_image(&[], image).map_err(|e| e.to_string())?;
    let mut vm = vm::Vm::new(classpath).map_err(|e| format!("the macro VM: {e}"))?;
    let compiled = catch_unwind(AssertUnwindSafe(|| {
        let sources = unit.files.iter().map(|f| SourceFile::new(f.name.clone(), f.text.clone())).collect();
        let mut macros = VmMacros { vm: &mut vm, sources, settings };
        let mut u = tasty::Universe::open_image(image);
        let generate = (lower::Backend::Native, lower::output::nir_with_semanticdb);
        lower::compile_units(&mut u, &unit.files, cfg, Some(&mut macros), generate)
    }));
    let ((files, found), warnings) = compiled
        .map_err(|p| lower::output::panicked(p.as_ref()))?
        .map_err(|r| format!("the own frontend refuses the sources: {}", r.what))?;
    let warnings = checked.shown_warnings(warnings);
    let located = Sources::new(&unit.files)?;
    for w in &warnings.items {
        let at = w.offset.map_or_else(String::new, |o| format!("{}: ", lower::position(&located, o)));
        eprintln!("warning: {at}{}", w.message);
    }
    if let Some(refusal) = checked.fatal_refusal(&warnings) {
        return Err(refusal.into());
    }
    let mains = lower::output::write_nir(files, classes)?;
    if let Some(settings) = semanticdb {
        typer::semanticdb::write(&unit.files, &[], (found, &warnings), settings, classes)?;
    }
    Ok(mains)
}
