//! Typing small inputs in `tests/typed`, against dotty 3.9.0's output recorded next to each in a
//! `.check` file (`just typer-checks`): the typed trees, or only the diagnostics of an input with
//! errors; `just typer-report` compares on dotty's tests.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::{dump, jvm_jars, library_jars};

fn typed(u: &mut Universe, path: &Path) -> String {
    let text = std::fs::read_to_string(path).expect("a test input");
    let options: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("//> using options "))
        .flat_map(str::split_whitespace)
        .collect();
    dump(u, &SourceFile::new(path.to_string_lossy(), text.as_str()), &options, false, false)
}

#[test]
fn typed_trees_and_diagnostics_match_dotty() {
    check_all("tests/typed", false);
}

#[test]
fn typed_trees_against_the_jdk_match_dotty() {
    if std::process::Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    check_all("tests/typed/jvm", true);
}

#[test]
fn alias_chains_through_objects_40_deep_type() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut text: String = (0..40).map(|i| format!("object O{i} {{ type T = O{}.T }}\n", i + 1)).collect();
    text.push_str("object O40 { type T = Int }\nobject Test { val x: O0.T = 1; val y = x + 1 }\n");
    let mut u = Universe::open(&jars).expect("the library");
    let typed = dump(&mut u, &SourceFile::new("Deep.scala", text.as_str()), &[], false, false);
    assert!(!typed.contains("== "), "{typed}");
}

#[test]
fn calls_of_an_abstract_result_type_30_deep_type() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut text = String::from(
        "trait Ops[+O] { type Repr[+P] <: Ops[P] }\n\
         trait Flow[-I, +O] extends Ops[O] {\n  \
           override type Repr[+P] <: Flow[I, P]\n  def map[T](f: O => T): Repr[T]\n}\n\
         object Test { def all(f: Flow[String, String]): Any = f",
    );
    text.push_str(&".map(b => b)".repeat(30));
    text.push_str(" }\n");
    let mut u = Universe::open(&jars).expect("the library");
    let typed = dump(&mut u, &SourceFile::new("Deep.scala", text.as_str()), &[], false, false);
    assert!(!typed.contains("== "), "{typed}");
}

#[test]
fn refinement_chains_40_deep_type() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let mut text = String::from("trait B { type U }\ntype R0 = B { type U = Int }\n");
    text.extend((1..=40).map(|i| format!("type R{i} = B {{ type U = R{}#U }}\n", i - 1)));
    text.push_str("object Test { val x: R40#U = 1; val y = x + 1 }\n");
    let mut u = Universe::open(&jars).expect("the library");
    let typed = dump(&mut u, &SourceFile::new("Deep.scala", text.as_str()), &[], false, false);
    assert!(!typed.contains("== "), "{typed}");
}

#[test]
fn calls_nested_30_deep_infer_their_type_arguments() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let n = 30;
    let params: Vec<String> = (0..n).map(|i| format!("o{i}: Option[A{i}]")).collect();
    let tparams: Vec<String> = (0..n).map(|i| format!("A{i}")).collect();
    let pairs = (0..n - 1).rev().fold(format!("o{}", n - 1), |acc, i| format!("pair(o{i}, {acc})"));
    let text = format!(
        "object Test {{\n  def pair[M[_], A, B](a: M[A], b: M[B]): M[(A, B)] = ???\n  def all[{}]({}) = {pairs}.map(identity)\n}}\n",
        tparams.join(", "),
        params.join(", ")
    );
    let mut u = Universe::open(&jars).expect("the library");
    let typed = dump(&mut u, &SourceFile::new("Deep.scala", text.as_str()), &[], false, false);
    assert!(!typed.contains("== "), "{typed}");
}

#[test]
fn a_method_beside_a_function_field_taking_the_same_is_ambiguous() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let text = "class A {\n  val h: Any => Int = _ => 1\n  def h(x: Any): Int = 2\n}\n\
                object Test { def use = A().h(1) }\n";
    let mut u = Universe::open(&jars).expect("the library");
    let typed = dump(&mut u, &SourceFile::new("Ambiguous.scala", text), &[], false, false);
    assert!(typed.contains("\n== C E051"), "{typed}");
}

#[test]
fn ambiguities_of_methods_beside_values_with_apply_are_each_reported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let text = "trait A { def apply(x: Integer): A }\n\
                trait C { def apply(x: String): C = null }\n\
                object B {\n  def f(e: String): A = ???\n  val f: A = ???\n  val g: A = f(null)\n}\n\
                object D {\n  def f(e: Integer): C = null\n  val f: C = f(null)\n}\n";
    let mut u = Universe::open(&jars).expect("the library");
    let typed = dump(&mut u, &SourceFile::new("Ambiguous.scala", text), &[], false, false);
    assert_eq!(typed.matches("\n== C E051").count(), 2, "{typed}");
}

#[test]
fn nested_fbounded_wildcard_types_as_dotty_under_source_future() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        return;
    }
    let path = root.join("tests/typed/nested_fbounded_wildcard_future.scala");
    let text = std::fs::read_to_string(&path).expect("a test input");
    let mut u = Universe::open(&jars).expect("the library");
    let source = SourceFile::new(path.to_string_lossy(), text.as_str());
    let default = dump(&mut u, &source, &[], false, false);
    assert!(!default.contains("== "), "{default}");
    let mut u = Universe::open(&jars).expect("the library");
    assert_eq!(default, dump(&mut u, &source, &["-source", "future"], false, false));
}

/// Checks each input of `dir` against its `.check` file; with `jvm`, typed against the jars and
/// the JDK as the JVM backend types.
fn check_all(dir: &str, jvm: bool) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let libs = root.join("../../ref/libs");
    let jars = if jvm { jvm_jars(&libs) } else { library_jars(&libs) };
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut inputs: Vec<_> = std::fs::read_dir(root.join(dir))
        .expect("tests/typed")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "scala"))
        .collect();
    inputs.sort();
    assert!(!inputs.is_empty());
    in_parallel(&inputs, |input| {
        let mut u = Universe::open(&jars).expect("the library");
        if jvm {
            u.set_jdk(classfile::Jdk::default());
            u.set_jvm_target();
            u.use_java_classfiles(&[0]).expect("the library's class files");
        }
        let expected = std::fs::read_to_string(input.with_extension("check")).expect("a .check file");
        let actual = typed(&mut u, input);
        if expected.contains("\n== E ") {
            let codes = expected.contains("\n== C ");
            let shown = |l: &&str| l.starts_with("== ") && (codes || !l.starts_with("== C "));
            let diagnostics = |s: &str| s.lines().filter(shown).collect::<Vec<_>>().join("\n");
            assert_eq!(diagnostics(&actual), diagnostics(&expected), "{}", input.display());
        } else {
            assert_eq!(actual, expected, "{}", input.display());
        }
    });
}

/// Runs `check` on each of `items`, on as many threads as there are cores.
fn in_parallel<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    check(item);
                }
            });
        }
    });
}
