//! Scala sources to NIR through the own frontend, typed together as one unit, cached by the
//! sources, their options, the library jars and the build.

use crate::R;
use crate::mode::Mode;
use libimage::{Image, cache};
use libs::deps::Libraries;
use libs::{BUILD, NATIVE, SCALA, cache_dir};
use lower::directives::without_header;
use lower::{Options, driver};
use macros::{Settings, VmMacros};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use syntax::diag::Diagnostics;
use syntax::source::{SourceFile, Sources};

/// Source files read, each also by its path as given, with the compiler options (those given,
/// then those of their directives), libraries and linker options of their `//> using`
/// directives; and the quirks its macros run with.
pub struct Unit {
    pub files: Vec<SourceFile>,
    pub given: Vec<String>,
    /// The directory the files are named relative to, if not the working directory.
    pub root: Option<PathBuf>,
    pub options: Vec<String>,
    pub libraries: Libraries,
    pub linking: Vec<String>,
    /// The build mode of their `//> using nativeMode` directives.
    pub mode: Option<Mode>,
    pub quirks: vm::Quirks,
}

/// Reads `paths` with compiler options `options`, each named by its path relative to `root`,
/// else to the working directory (dotty's `SourceFile.relativePath`), with the shebang line
/// blanked, or the first directive the own frontend does not honour. A repository directory is
/// relative to its file's.
pub fn read(paths: &[PathBuf], root: Option<&Path>, options: &[String]) -> R<Unit> {
    let working = |r: &Path| r.canonicalize().ok() == Path::new(".").canonicalize().ok();
    let mut unit = Unit {
        files: Vec::new(),
        given: Vec::new(),
        root: root.filter(|r| !working(r)).map(Path::to_owned),
        options: options.to_vec(),
        libraries: Libraries::default(),
        linking: Vec::new(),
        mode: None,
        quirks: Default::default(),
    };
    for path in paths {
        let given = path.to_string_lossy().into_owned();
        let name = match root {
            Some(r) => path
                .strip_prefix(r)
                .map_err(|_| format!("{} is not under {}", path.display(), r.display()))?
                .to_string_lossy()
                .into_owned(),
            None => driver::relative_path(&given),
        };
        let text = std::fs::read_to_string(path).map_err(|e| format!("{name}: {e}"))?;
        let lower::directives::Directives { options, deps, repositories, linking, mode } =
            driver::directives(&text).map_err(|e| format!("{name}: {e}"))?;
        unit.options.extend(options.into_iter().map(str::to_owned));
        unit.linking.extend(linking.into_iter().map(str::to_owned));
        if let Some(named) = mode {
            let m = Mode::named(named, &name)?;
            if unit.mode.is_some_and(|other| other != m) {
                return Err(format!("{name}: `//> using nativeMode {named}` differs from another file's"));
            }
            unit.mode = Some(m);
        }
        let deps: Vec<String> = deps.into_iter().map(|(_, d)| d.to_owned()).collect();
        let repositories: Vec<String> = repositories.into_iter().map(str::to_owned).collect();
        unit.libraries.add(&deps, &repositories, path.parent().unwrap_or(Path::new("")));
        unit.files.push(SourceFile::new(name, without_header(&text)));
        unit.given.push(given);
    }
    Ok(unit)
}

/// Refuses the SemanticDB files of `unit` if its sources are named relative to a directory other
/// than the working directory.
pub fn check_semanticdb_root(unit: &Unit) -> R<()> {
    match &unit.root {
        Some(root) => Err(format!(
            "the own frontend does not support -Xsemanticdb with --sourceroot {}",
            root.display()
        )),
        None => Ok(()),
    }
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
    let built = build(unit, (image, jars), &staging.join("classes")).and_then(|mains| {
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

/// Compiles `unit` of one file with `options`, without its TASTy, which no other file needs; its
/// macro calls run in a VM over `image`.
fn compile_alone(
    unit: &Unit,
    image: &'static Image,
    options: &Options,
) -> R<(Vec<lower::NirFile>, Diagnostics)> {
    let (cfg, settings) = (options.config, Settings { quirks: unit.quirks, ..options.macros.clone() });
    let classpath = vm::Classpath::with_image(&[], image).map_err(|e| e.to_string())?;
    let mut vm = vm::Vm::new(classpath).map_err(|e| format!("the macro VM: {e}"))?;
    let compiled = catch_unwind(AssertUnwindSafe(|| {
        let sources = unit.files.iter().map(|f| SourceFile::new(f.name.clone(), f.text.clone())).collect();
        let mut macros = VmMacros { vm: &mut vm, sources, settings };
        let mut u = tasty::Universe::open_image(image);
        u.set_java_release(options.java_output_version);
        lower::compile_sources(&mut u, &unit.files, cfg, Some(&mut macros))
    }));
    compiled
        .map_err(|p| lower::output::panicked(p.as_ref()))?
        .map_err(|r| format!("the own frontend refuses the sources: {}", r.what))
}

/// Writes the NIR files of `unit` under `classes` and returns their main classes, sorted; its
/// macro calls run in a VM over `image` of `jars`, those of macros the unit defines in another
/// file in a later run (`compile::for_executable`).
fn build(unit: &Unit, (image, jars): (&'static Image, &[PathBuf]), classes: &Path) -> R<Vec<String>> {
    let options: Vec<&str> = unit.options.iter().map(String::as_str).collect();
    let mut checked = driver::checked_options(&options)?;
    checked.config.needs_every_file = true;
    let (files, warnings) = match unit.files.len() {
        1 => compile_alone(unit, image, &checked)?,
        _ => crate::compile::for_executable(unit, image, (&checked, jars), classes)
            .map_err(|what| format!("the own frontend refuses the sources: {what}"))?,
    };
    let warnings = checked.shown_warnings(warnings, &unit.files);
    let located = Sources::new(&unit.files)?;
    for w in &warnings.items {
        let at = w.offset.map_or_else(String::new, |o| format!("{}: ", lower::position(&located, o)));
        eprintln!("warning: {at}{}", w.message);
    }
    if let Some(refusal) = checked.fatal_refusal(&warnings) {
        return Err(refusal.into());
    }
    lower::output::write_nir(files, classes)
}
