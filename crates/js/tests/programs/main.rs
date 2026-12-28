//! Compiles each program that `tests/js/<name>/sjsir` holds dotty's Scala.js IR of, its Scala files
//! those of `tests/js/<name>`, else of `tests/jvm/<name>`, with scivolo-js and requires dotty's
//! `.sjsir` files, also of its library in `lib` if it has one, compiled first, the program against
//! dotty's TASTy of it in `tasty`: the same files with the same bytes, but for the order of the static forwarders
//! and of the exported JS members of Scala classes, which dotty takes from hash sets of member
//! names. Runs each under node against its `.check`:
//! together with the others (`together`), or, when it lists module kinds in `.modules` or is one of
//! `ALONE`, linked alone with scala-js-ld to each module kind, for the ECMAScript version its
//! `.esversion` names if it has one, beside its JavaScript files, which may load it as a module
//! instead of its `main` method. Requires the programs of
//! `tests/js/refused` refused as their first line says.

mod neg;
mod together;

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use sjsir::{ClassDef, ClassKind, JsMethodPropDef, MemberNamespace, MethodDef, Tree, TreeKind};

/// The lines of context around the first difference of two printed members.
const CONTEXT_LINES: usize = 12;
/// The IR name of the method a program runs.
const MAIN_METHOD: &str = "main;[Ljava.lang.String;V";
/// The longest a compile, link or run of a test program may take.
const TIMEOUT: Duration = Duration::from_secs(120);
/// The programs linked and run alone, though they list no module kinds: those whose output names
/// their classes, `jsfunctions` and `junit`, which print after their `main` returned,
/// `reflectivebootstrapper`, which looks its classes up by name, and `librarymacro`, compiled
/// against a jar outside `ref/libs`.
const ALONE: &[&str] = &[
    "classofpos",
    "javaenums",
    "jsfunctions",
    "jsvalueboundary",
    "junit",
    "librarymacro",
    "reflectivebootstrapper",
    "valueclass",
];
/// The interval at which a running subprocess is polled.
const POLL: Duration = Duration::from_millis(20);
/// The start of the first line of a refused program, followed by the refusal it expects.
const REFUSAL_COMMENT: &str = "// refused: ";
/// The directory of `tests/js` of the refused programs.
const REFUSED: &str = "refused";
/// The directory of `tests/js` of what a user of scivolo-js's output prints (tests/link.rs).
const USERS: &str = "users";
/// The directory of a program's library, compiled before the program.
const LIB: &str = "lib";
/// The directory of a program of dotty's TASTy of its library, which the program is compiled
/// against.
const LIB_TASTY: &str = "tasty";
/// The path prefix of the Scala.js jars in `scripts/fetch-libs.sh`'s list.
const SCALA_JS_JARS: &str = "org/scala-js/";
/// The module kind of the programs that list none.
const NO_MODULE: &str = "NoModule";
/// The module kind whose output node runs as an ES module, from a `.mjs` file.
const ES_MODULE: &str = "ESModule";
/// The extensions of the JavaScript files of a program's directory, copied beside its linked module.
const JS_EXTENSIONS: &[&str] = &["js", "cjs", "mjs"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// All of `stream`, read on a thread of its own.
fn drain(mut stream: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stream.read_to_end(&mut bytes);
        bytes
    })
}

/// Runs `cmd`, stopped and refused after `TIMEOUT`.
fn output(cmd: &mut Command, what: &str) -> Result<Output, String> {
    output_within(cmd, what, TIMEOUT)
}

/// Runs `cmd`, stopped and refused after `limit`.
fn output_within(cmd: &mut Command, what: &str, limit: Duration) -> Result<Output, String> {
    let mut child =
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{what}: {e}"))?;
    let stdout = drain(child.stdout.take().expect("piped stdout"));
    let stderr = drain(child.stderr.take().expect("piped stderr"));
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("{what}: {e}"))? {
            break status;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{what}: timeout after {limit:?}"));
        }
        std::thread::sleep(POLL);
    };
    let (stdout, stderr) = (stdout.join().expect(what), stderr.join().expect(what));
    Ok(Output { status, stdout, stderr })
}

/// Collects the `.sjsir` files under `dir`, by their path from it.
fn sjsir_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    files_with(dir, "sjsir")
}

/// Collects the files of extension `ext` under `dir`, by their path from it.
fn files_with(dir: &Path, ext: &str) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("reading {d:?}: {e}")) {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|x| x == ext) {
                let name = path.strip_prefix(dir).expect("a file under dir").to_string_lossy().into_owned();
                out.insert(name, std::fs::read(&path).expect("a compiled file"));
            }
        }
    }
    out
}

/// Lists the Scala files of directory `dir`, a path from the repository root.
fn scala_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root().join(dir)) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .map(|e| dir.join(e.expect("a directory entry").file_name()))
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    out.sort();
    out
}

/// Lists the Scala files of program `name`: those of `tests/js/<name>`, else of `tests/jvm/<name>`.
fn sources(name: &str) -> Vec<PathBuf> {
    let own = scala_files(&Path::new("tests/js").join(name));
    if own.is_empty() { scala_files(&Path::new("tests/jvm").join(name)) } else { own }
}

/// Lists the jars program `name` is compiled against beyond the standard ones: the lines of
/// `tests/js/<name>/<name>.cp`, as its `//> using dep` directives (or scala-cli's `--jar`) name
/// them for dotty.
fn classpath(name: &str) -> Vec<PathBuf> {
    listed_jars(&root().join("tests/js").join(name).join(format!("{name}.cp")))
}

/// Lists the jars named by the lines of `file`, if it exists: a jar of `ref/libs` by its name,
/// another by its path from the repository root.
fn listed_jars(file: &Path) -> Vec<PathBuf> {
    let jars = std::fs::read_to_string(file).unwrap_or_default();
    jars.lines()
        .map(|jar| match jar.contains('/') {
            true => root().join(jar),
            false => root().join("ref/libs").join(jar),
        })
        .collect()
}

/// Compiles `sources` with scivolo-js from the repository root, as dotty compiled them (source
/// URIs relative to the root), into `tmp/js-test/<out>`, against the jars `cp`; a refusal gives
/// its error output.
fn compile(sources: &[PathBuf], out: &str, cp: &[PathBuf]) -> Result<PathBuf, String> {
    let out = Path::new("tmp/js-test").join(out);
    let _ = std::fs::remove_dir_all(root().join(&out));
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    cmd.current_dir(root());
    cmd.arg(format!("--scalac-option=-scalajs-mapSourceURI:file://{}/", root().display()));
    for jar in cp {
        cmd.arg("--cp").arg(jar);
    }
    cmd.arg("-d").arg(&out).args(sources);
    let run = output(&mut cmd, "scivolo-js")?;
    match run.status.success() {
        true => Ok(root().join(out)),
        false => Err(String::from_utf8_lossy(&run.stderr).into_owned()),
    }
}

/// Tells whether `m` is a static forwarder: a public static method calling a method of an object.
fn is_forwarder(m: &MethodDef) -> bool {
    let calls_object = matches!(
        &m.body,
        Some(Tree { kind: TreeKind::Apply { receiver, .. }, .. })
            if matches!(receiver.kind, TreeKind::LoadModule(_))
    );
    m.flags.namespace() == Some(MemberNamespace::PublicStatic) && calls_object
}

/// Reads class `bytes` with its trailing static forwarders sorted by name, and the JS members
/// of a Scala class, its exports, which dotty orders by hashing member names.
fn normalized(bytes: &[u8]) -> ClassDef {
    let mut class = sjsir::deserialize(bytes).expect("an IR file");
    let start = class.methods.len() - class.methods.iter().rev().take_while(|m| is_forwarder(m)).count();
    class.methods[start..].sort_by_cached_key(|m| m.name.name.display());
    if matches!(class.kind, ClassKind::Class | ClassKind::ModuleClass) {
        class.js_method_props.sort_by_cached_key(|p| match p {
            JsMethodPropDef::Method(m) => format!("{:?}", m.name),
            JsMethodPropDef::Property(p) => format!("{:?}", p.name),
        });
    }
    class
}

/// Prints the lines around the first difference of the debug forms of `ours` and `dottys`.
fn first_difference(ours: &impl std::fmt::Debug, dottys: &impl std::fmt::Debug) -> String {
    let (ours, dottys) = (format!("{ours:#?}"), format!("{dottys:#?}"));
    let (ours, dottys): (Vec<&str>, Vec<&str>) = (ours.lines().collect(), dottys.lines().collect());
    let at = ours.iter().zip(&dottys).take_while(|(a, b)| a == b).count();
    let window = |lines: &[&str]| {
        let from = at.saturating_sub(CONTEXT_LINES);
        lines[from..(at + CONTEXT_LINES).min(lines.len())].join("\n")
    };
    format!("--- ours, line {at}:\n{}\n--- dotty's:\n{}", window(&ours), window(&dottys))
}

/// Describes how class `ours` differs from `dottys`, if it does.
fn class_difference(ours: &ClassDef, dottys: &ClassDef) -> Option<String> {
    if ours == dottys {
        return None;
    }
    let methods = ours.methods.iter().zip(&dottys.methods);
    if let Some((a, b)) = methods.into_iter().find(|(a, b)| a != b) {
        return Some(format!("method {}:\n{}", b.name.name.display(), first_difference(a, b)));
    }
    let (mut a, mut b) = (ours.clone(), dottys.clone());
    let names = |c: &ClassDef| c.methods.iter().map(|m| m.name.name.display()).collect::<Vec<_>>();
    let methods = format!("methods {:?}, dotty's {:?}", names(ours), names(dottys));
    (a.methods, b.methods) = (Vec::new(), Vec::new());
    Some(format!("{methods}\n{}", first_difference(&a, &b)))
}

/// Describes how the IR scivolo-js wrote for program `name` into the directories `outs` differs
/// from dotty's.
fn ir_difference(name: &str, outs: &[&Path]) -> Option<String> {
    let expected = sjsir_files(&root().join("tests/js").join(name).join("sjsir"));
    let actual: BTreeMap<String, Vec<u8>> = outs.iter().flat_map(|o| sjsir_files(o)).collect();
    let (ours, dottys): (Vec<&String>, Vec<&String>) = (actual.keys().collect(), expected.keys().collect());
    if ours != dottys {
        return Some(format!("{name}: files {ours:?}, dotty's {dottys:?}"));
    }
    for (file, bytes) in &expected {
        if actual[file] != *bytes
            && let Some(d) = class_difference(&normalized(&actual[file]), &normalized(bytes))
        {
            return Some(format!("{name}/{file}: {d}"));
        }
    }
    None
}

/// Lists the directories of `tests/js` but `refused`, `neg` and `users`, each with whether it
/// holds dotty's IR.
fn program_dirs() -> Vec<(String, bool)> {
    let entries = std::fs::read_dir(root().join("tests/js")).expect("tests/js");
    let mut out: Vec<(String, bool)> = entries
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .is_some_and(|n| ![REFUSED, neg::NEG, USERS].contains(&n.to_str().unwrap_or_default()))
        })
        .map(|p| (p.file_name().expect("a name").to_string_lossy().into_owned(), p.join("sjsir").is_dir()))
        .collect();
    out.sort();
    out
}

/// Lists the programs `tests/js` holds dotty's IR of.
fn programs() -> Vec<String> {
    program_dirs().into_iter().filter(|(_, ir)| *ir).map(|(n, _)| n).collect()
}

/// Runs `check` on each of `items`, on as many threads as there are cores, and returns its
/// results in the order of `items`.
fn in_parallel<T: Sync, R: Send>(items: &[T], check: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    let mut results: Vec<(usize, R)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { return done };
                        done.push((i, check(item)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_else(|p| std::panic::resume_unwind(p))).collect()
    });
    results.sort_by_key(|(i, _)| *i);
    results.into_iter().map(|(_, r)| r).collect()
}

/// Tells whether program `name` is linked and run alone: it lists module kinds, names an
/// ECMAScript version, has a library or is one of `ALONE`.
fn runs_alone(name: &str) -> bool {
    let dir = root().join("tests/js").join(name);
    ALONE.contains(&name)
        || dir.join(format!("{name}.modules")).exists()
        || dir.join(format!("{name}.esversion")).exists()
        || dir.join(LIB).is_dir()
}

/// Compiles the library of program `name`, the Scala files of `tests/js/<name>/lib`, into
/// `tmp/js-test/<name>-lib`, if it has one; a refusal gives its error output.
fn compile_library(name: &str, cp: &[PathBuf]) -> Result<Option<PathBuf>, String> {
    let sources = scala_files(&Path::new("tests/js").join(name).join(LIB));
    if sources.is_empty() {
        return Ok(None);
    }
    compile(&sources, &format!("{name}-{LIB}"), cp).map(Some)
}

/// The spans of the Positions section of TASTy `bytes`, in the order of their addresses.
fn tasty_spans(bytes: &[u8]) -> Vec<tasty::TastySpan> {
    let t = tasty::Tasty::parse(bytes).expect("a TASTy file");
    let positions = t.section("Positions").expect("a Positions section").bytes;
    let mut spans: Vec<_> = tasty::decode_positions(positions).expect("positions").into_iter().collect();
    spans.sort_by_key(|&(a, _)| a);
    spans.into_iter().map(|(_, s)| s).collect()
}

/// Describes, per TASTy file of our library of program `name` in `lib`, the first span that dotty's
/// TASTy of the file in `tests/js/<name>/tasty` lacks, e.g. one with a point where dotty's is
/// synthetic.
fn span_differences(name: &str, lib: &Path) -> Vec<String> {
    let dottys = files_with(&root().join("tests/js").join(name).join(LIB_TASTY), "tasty");
    let mut out = Vec::new();
    for (file, ours) in files_with(lib, "tasty") {
        let Some(theirs) = dottys.get(&file) else {
            out.push(format!("{name}: dotty has no {file}"));
            continue;
        };
        let theirs = tasty_spans(theirs);
        let extra = tasty_spans(&ours).into_iter().find(|s| !theirs.contains(s));
        out.extend(extra.map(|s| format!("{name}: {file} has span {s:?}, dotty's not")));
    }
    out
}

/// Reads the ECMAScript version program `name` is linked for, the line of
/// `tests/js/<name>/<name>.esversion`, if there is one.
fn es_version(name: &str) -> Option<String> {
    let file = root().join("tests/js").join(name).join(format!("{name}.esversion"));
    std::fs::read_to_string(file).ok().map(|v| v.trim().to_owned())
}

/// How program `name` differs from dotty's, and the class of its `main` when it is to run
/// together with the others.
struct Compiled {
    differences: Vec<String>,
    together: Option<String>,
}

/// Describes how program `name` differs from dotty's: its IR and its library's, and, with
/// `linker`, how it runs under node when it runs alone. A program with a library is compiled
/// against dotty's TASTy of it, linked with our IR of it, and compiled against our TASTy of it to
/// the same IR; our TASTy of it has only spans dotty's has.
fn program_differences(name: &str, linker: Option<&Linker>) -> Compiled {
    let refused = |e| Compiled { differences: vec![format!("{name}: refused: {e}")], together: None };
    let cp = classpath(name);
    let library = match compile_library(name, &cp) {
        Ok(library) => library,
        Err(e) => return refused(e),
    };
    let lib_tasty = library.as_ref().map(|_| root().join("tests/js").join(name).join(LIB_TASTY));
    let out = match compile(&sources(name), name, &[cp.clone(), lib_tasty.into_iter().collect()].concat()) {
        Ok(out) => out,
        Err(e) => return refused(e),
    };
    let outs: Vec<&Path> = std::iter::once(out.as_path()).chain(library.as_deref()).collect();
    let mut ir: Vec<String> = ir_difference(name, &outs).into_iter().collect();
    if let Some(lib) = &library {
        ir.extend(span_differences(name, lib));
        let against_ours = format!("{name}-{LIB}-tasty");
        match compile(&sources(name), &against_ours, &[cp, vec![lib.clone()]].concat()) {
            Ok(out) => {
                ir.extend(ir_difference(name, &[&out, lib]).map(|d| format!("against our TASTy: {d}")))
            }
            Err(e) => ir.push(format!("{name}: refused against our TASTy: {e}")),
        }
    }
    if !runs_alone(name) {
        let main = main_class(&out);
        let no_main = main.is_none().then(|| format!("{name}: no main method"));
        let differences = ir.into_iter().chain(no_main.filter(|_| linker.is_some())).collect();
        return Compiled { differences, together: main };
    }
    let runs = linker.into_iter().flat_map(|l| {
        let libs = [&l.libs[..], library.as_slice()].concat();
        module_kinds(name)
            .into_iter()
            .filter_map(|kind| run_difference(&l.ld, &libs, name, &out, &kind))
            .collect::<Vec<_>>()
    });
    Compiled { differences: ir.into_iter().chain(runs).collect(), together: None }
}

#[test]
fn programs_compile_to_dottys_scala_js_ir_and_run_as_dottys_under_node() {
    let linker = linker_and_libraries();
    let mut failures: Vec<String> = program_dirs()
        .into_iter()
        .filter(|(_, ir)| !ir)
        .map(|(n, _)| format!("tests/js/{n}: no dotty IR (`just js-expect {n}`)"))
        .collect();
    let programs = programs();
    let compiled = in_parallel(&programs, |n| program_differences(n, linker.as_ref()));
    let mains: Vec<(String, String)> = programs
        .iter()
        .zip(&compiled)
        .filter_map(|(name, c)| Some((name.clone(), c.together.clone()?)))
        .collect();
    failures.extend(compiled.into_iter().flat_map(|c| c.differences));
    if let Some(linker) = &linker {
        failures.extend(together::run_together(linker, &mains));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn programs_beyond_scala_js_support_are_refused() {
    let mut failures = Vec::new();
    for source in scala_files(&Path::new("tests/js").join(REFUSED)) {
        let name = source.file_stem().expect("a file name").to_string_lossy().into_owned();
        let text = std::fs::read_to_string(root().join(&source)).expect("a refused program");
        let Some(refusal) = text.lines().next().and_then(|l| l.strip_prefix(REFUSAL_COMMENT)) else {
            failures.push(format!("{name}: no `{REFUSAL_COMMENT}` first line"));
            continue;
        };
        let cp = listed_jars(&root().join(source.with_extension("cp")));
        match compile(std::slice::from_ref(&source), &format!("{REFUSED}/{name}"), &cp) {
            Ok(_) => failures.push(format!("{name}: compiled")),
            Err(e) if e.contains(refusal) && !e.contains("panicked") => {}
            Err(e) => failures.push(format!("{name}: expected `{refusal}`, got: {e}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Finds the class with the static `main` method of program output `out` (the class of the
/// forwarders of the object defining it).
fn main_class(out: &Path) -> Option<String> {
    let classes = sjsir_files(out).into_values().map(|b| sjsir::deserialize(&b).expect("an IR file"));
    let mut mains = classes.filter(|c| {
        c.methods.iter().any(|m| {
            m.flags.namespace() == Some(MemberNamespace::PublicStatic) && m.name.name.display() == MAIN_METHOD
        })
    });
    mains.next().map(|c| c.name.name.as_str().to_owned())
}

/// Determines the expected output of program `name`: `tests/js/<name>/<name>.check`, where
/// Scala.js prints otherwise, else the JVM's.
fn check_file(name: &str) -> PathBuf {
    let own = root().join("tests/js").join(name).join(format!("{name}.check"));
    if own.exists() { own } else { root().join("tests/jvm").join(name).join(format!("{name}.check")) }
}

/// Lists the Scala.js libraries programs link with, in `ref/libs`, as `scripts/fetch-libs.sh`
/// fetches them: those of `libs::SCALA_JS` and Scala's library built for Scala.js.
fn scala_js_libraries() -> Vec<PathBuf> {
    let list = std::fs::read_to_string(root().join("scripts/fetch-libs.sh")).expect("scripts/fetch-libs.sh");
    let versions = [format!("/{}/", libs::SCALA_JS), format!("/{}/", libs::SCALA)];
    let pinned = |l: &&str| versions.iter().any(|v| l.contains(v.as_str()));
    let jars = list.lines().filter(|l| l.contains(SCALA_JS_JARS)).filter(pinned);
    jars.filter_map(|l| l.rsplit('/').next()).map(|jar| root().join("ref/libs").join(jar.trim())).collect()
}

/// Lists the module kinds program `name` is linked to: the lines of `tests/js/<name>/<name>.modules`,
/// else `NoModule`.
fn module_kinds(name: &str) -> Vec<String> {
    let file = root().join("tests/js").join(name).join(format!("{name}.modules"));
    match std::fs::read_to_string(file) {
        Ok(kinds) => kinds.lines().map(str::to_owned).collect(),
        Err(_) => vec![NO_MODULE.to_owned()],
    }
}

/// Copies the JavaScript files of `tests/js/<name>` (`.js`, `.cjs`, `.mjs`) into directory `js`.
fn copy_js_files(name: &str, js: &Path) {
    let dir = root().join("tests/js").join(name);
    for entry in std::fs::read_dir(&dir).expect("the program's directory") {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_some_and(|e| JS_EXTENSIONS.iter().any(|x| e == *x)) {
            std::fs::copy(&path, js.join(path.file_name().expect("a name"))).expect("copying a JS file");
        }
    }
}

/// Links program `name`'s IR in `out` with scala-js-ld `ld` and `libs` to module kind `kind`, runs
/// it under node and describes how it fails or how its output differs from its `.check`, if it does.
/// A program with a JavaScript file of its name for the kind's extension (`.js`, `.mjs` for an ES
/// module) runs as that file, which loads the linked module from `./main.js` (`./main.mjs`); it needs
/// no `main` method.
fn run_difference(ld: &Path, libs: &[PathBuf], name: &str, out: &Path, kind: &str) -> Option<String> {
    let js = root().join("tmp/js-test/run").join(name).join(kind);
    let _ = std::fs::remove_dir_all(&js);
    std::fs::create_dir_all(&js).expect("the output directory");
    let extension = match kind {
        ES_MODULE => "mjs",
        _ => "js",
    };
    let (file, driver) = (format!("main.{extension}"), format!("{name}.{extension}"));
    let has_driver = root().join("tests/js").join(name).join(&driver).exists();
    let run_file = if has_driver { driver } else { file.clone() };
    let main = main_class(out);
    if main.is_none() && run_file == file {
        return Some(format!("{name}: no main method"));
    }
    let mut link = Command::new(ld);
    link.args(["-q", "-c", "--noStdlib", "-n", "-z"]).arg(&js).args([
        "-k",
        kind,
        "--jsFilePattern",
        &format!("%s.{extension}"),
    ]);
    if let Some(main) = main {
        link.args(["-mm", &format!("{main}.main")]);
    }
    if let Some(version) = es_version(name) {
        link.args(["--esVersion", &version]);
    }
    link.arg(out);
    match output(link.args(libs), "scala-js-ld") {
        Ok(link) if link.status.success() => {}
        Ok(link) => {
            return Some(format!("{name}: linking failed: {}", String::from_utf8_lossy(&link.stderr)));
        }
        Err(e) => return Some(format!("{name}: {e}")),
    }
    copy_js_files(name, &js);
    let run = match output(Command::new("node").arg(js.join(run_file)), "node") {
        Ok(run) => run,
        Err(e) => return Some(format!("{name}: {e}")),
    };
    let (printed, errors) = (String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    let check = check_file(name);
    let Ok(expected) = std::fs::read_to_string(&check) else {
        return Some(format!("{name}: no {}", check.display()));
    };
    (!run.status.success() || printed != expected)
        .then(|| format!("{name}: {}, printed\n{printed}expected\n{expected}stderr\n{errors}", run.status))
}

/// scala-js-ld and the Scala.js libraries programs link with.
struct Linker {
    ld: PathBuf,
    libs: Vec<PathBuf>,
}

/// Locates scala-js-ld and the Scala.js libraries if they and node are present; fails the test
/// in CI if not.
fn linker_and_libraries() -> Option<Linker> {
    let libs = scala_js_libraries();
    let present = !libs.is_empty() && libs.iter().all(|l| l.exists());
    let node = output(Command::new("node").arg("--version"), "node").is_ok_and(|o| o.status.success());
    let Some(ld) = jsgen::link::linker().ok().filter(|_| present && node) else {
        assert!(
            std::env::var_os("CI").is_none(),
            "scala-js-ld, node or the Scala.js libraries {libs:?} missing"
        );
        eprintln!(
            "scala-js-ld, node or the Scala.js libraries {libs:?} missing (`just fetch-scala-js-ld fetch-libs`): runs skipped"
        );
        return None;
    };
    Some(Linker { ld, libs })
}
