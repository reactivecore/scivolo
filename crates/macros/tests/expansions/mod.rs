//! The macro calls of the inputs in `tests/inlined` expanded in the VM, against the `Inlined`
//! trees of dotty 3.9.0's `inlining` phase recorded next to each in a `.check` file
//! (`just typer-checks`), which ran the same library's class files on the JVM; each test binary
//! runs one VM, the collector serving one per process.

use macros::VmMacros;
use std::path::{Path, PathBuf};
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::{dump_with, library_jars};
use vm::{Classpath, Vm};

/// The refusal of a macro reading the flags of a definition whose type is inferred, where dotty
/// lists `Recursive value a needs type` among the errors of `typeCheckErrors` (#831).
const COMPLETING: &str = "== unsupported a macro reading the type or members of a definition";

/// The inputs refused as `COMPLETING`: each reads its own `val a` or `def f` by another operation,
/// or catches dotty's `CyclicReference` but reads its message or lets it leave the macro, or
/// reads a type referring to it, which dotty answers.
const COMPLETING_INPUTS: &[&str] = &[
    "completing_base_classes",
    "completing_caught_message",
    "completing_caught_nested",
    "completing_caught_runtime",
    "completing_caught_same",
    "completing_caught_string",
    "completing_caught_wrapped",
    "completing_children",
    "completing_class_symbol",
    "completing_declared_fields",
    "completing_declared_method",
    "completing_def",
    "completing_field_member",
    "completing_field_members",
    "completing_is_subtype",
    "completing_member_type",
    "completing_method_members",
    "completing_overridden",
    "completing_overriding",
    "completing_owners",
    "completing_type_member",
    "completing_type_symbol",
    "completing_val_def",
    "completing_widen",
    "completing_widen_by_name",
];

/// The difference of the `completing_caught` inputs: right after the expanded string, the call
/// trace of a transparent macro, which dotty selects from the package of its top-level class.
pub const MACRO_TRACE: &str = "differs at 241\n";

/// Expands the inputs with the macro library `jar` of `tests/macros/lib`, its NIR lowered from
/// its TASTy if `from_tasty`; the inputs of `open` and `COMPLETING_INPUTS` differ from dotty's as
/// they say.
fn run(jar: &str, from_tasty: bool, open: &[(&str, &str)]) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = root.join("tests/macros/lib").join(jar);
    let jars = libs::jars()?;
    let image = libs::image(&jars).map_err(|e| e.to_string())?;
    let mut tasty = library_jars(&root.join("ref/libs"));
    let nir = if from_tasty { Vec::new() } else { vec![lib.clone()] };
    let classpath = Classpath::with_image(&nir, image).map_err(|e| e.to_string())?;
    let mut vm = Vm::new(classpath).map_err(|e| e.to_string())?;
    if from_tasty {
        let provider = lower::TastyNir::new(&tasty, std::slice::from_ref(&lib), lower::Declared::default());
        vm.world.set_missing(Box::new(provider));
    }
    tasty.push(lib);
    let mut inputs: Vec<PathBuf> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/inlined"))
            .map_err(|e| e.to_string())?
            .map(|e| e.expect("an entry").path())
            .filter(|p| p.extension().is_some_and(|e| e == "scala"))
            .collect();
    inputs.sort();
    let mut failures = Vec::new();
    for input in inputs {
        let expected = std::fs::read_to_string(input.with_extension("check")).expect("a .check file");
        let text = std::fs::read_to_string(&input).expect("a test input");
        let mut u = Universe::open(&tasty).map_err(|e| e.to_string())?;
        u.use_java_classfiles(&[tasty.len() - 1]).map_err(|e| e.to_string())?;
        let source = SourceFile::new(input.to_string_lossy(), text.as_str());
        let sources = vec![SourceFile::new(source.name.clone(), text.as_str())];
        let mut runner = VmMacros { vm: &mut vm, sources, settings: Default::default() };
        let directives = text.lines().filter_map(|l| l.strip_prefix("//> using options "));
        let options: Vec<&str> = directives.flat_map(str::split_whitespace).collect();
        let actual = dump_with(&mut u, &source, &options, (false, true), Some(&mut runner));
        let name = input.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let failure = difference(&actual, &expected);
        let completing = COMPLETING_INPUTS.contains(&name.as_str()).then_some(COMPLETING);
        match (open.iter().find(|(n, _)| *n == name).map(|&(_, w)| w).or(completing), failure) {
            (Some(what), Some(f)) if f.contains(what) => {}
            (Some(what), f) => failures.push(format!("{name}: no longer {what}: {f:?}")),
            (None, Some(f)) => failures.push(format!("{name}: {f}")),
            (None, None) => {}
        }
    }
    match failures.is_empty() {
        true => Ok(()),
        false => panic!("{}", failures.join("\n")),
    }
}

/// How dump `actual` differs from dotty's `expected`: the diagnostics when dotty reports an
/// error, else the text around the first difference.
fn difference(actual: &str, expected: &str) -> Option<String> {
    if expected.contains("\n== E ") {
        let codes = expected.contains("\n== C ");
        let shown = |l: &&str| l.starts_with("== ") && (codes || !l.starts_with("== C "));
        let diagnostics = |s: &str| s.lines().filter(shown).collect::<Vec<_>>().join("\n");
        let (ours, dotty) = (diagnostics(actual), diagnostics(expected));
        return (ours != dotty).then(|| format!("diagnostics differ\n  dotty: {dotty}\n  ours:  {ours}"));
    }
    if actual == expected {
        return None;
    }
    let at = actual.bytes().zip(expected.bytes()).take_while(|(a, b)| a == b).count();
    let around = |s: &str| s.get(at.saturating_sub(300)..(at + 200).min(s.len())).unwrap_or("").to_owned();
    Some(format!("differs at {at}\n  dotty: {}\n  ours:  {}", around(expected), around(actual)))
}

/// Runs `run` on a thread of a large stack; skipped outside CI without the libraries.
pub fn on_a_large_stack(jar: &'static str, from_tasty: bool, open: &'static [(&str, &str)]) {
    let run = std::thread::Builder::new().stack_size(1 << 30).spawn(move || run(jar, from_tasty, open));
    match run.unwrap().join().unwrap() {
        Err(e) if e.contains("or the Coursier cache") && std::env::var_os("CI").is_none() => {
            eprintln!("skipped: Scala Native libraries are not in the Coursier cache");
        }
        run => run.unwrap(),
    }
}
