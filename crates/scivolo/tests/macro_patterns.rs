//! Macros and inline methods of tests/jvm in a jar of NIR and TASTy, called from a script: they
//! match in the VM what they match on the JVM.

mod run_limit;

use lower::Backend;
use lower::output::nir_with_tasty;
use run_limit::RUN_TIMEOUT_SECS;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `source` into a jar of its NIR and TASTy files at `jar`.
fn compile_jar(source: &Path, jar: &Path) {
    let library = typer::dump::library_jars(&root().join("ref/libs"));
    let file = SourceFile::new("Macros.scala", std::fs::read_to_string(source).expect("a source"));
    let mut open = || Universe::open(&library).expect("the library");
    let generate = (Backend::NativeWithTasty, nir_with_tasty);
    let compiled = lower::compile_isolated(
        &mut open,
        &[file],
        (Config::from_options(&[]), &lower::MetUniques::default()),
        None,
        generate,
    )
    .map(|i| i.out);
    let lowered = compiled.unwrap_or_else(|e| panic!("{source:?}: {}", e.one_line()));

    let mut zip = zip::ZipWriter::new(std::fs::File::create(jar).expect("a jar"));
    let nir = lowered.nir.into_iter().map(|f| (format!("{}.nir", f.name.replace('.', "/")), f.bytes));
    for (path, bytes) in nir.chain(lowered.tasty.into_iter().map(|f| (f.path, f.bytes))) {
        zip.start_file(path, zip::write::SimpleFileOptions::default()).expect("an entry");
        zip.write_all(&bytes).expect("writing an entry");
    }
    zip.finish().expect("a jar");
}

/// Runs `name` of tests/jvm as a script against a jar of its Macros.scala and compares its output
/// with its check.
fn prints_the_check(name: &str) {
    if libs::jars().is_err() && std::env::var_os("CI").is_none() {
        return eprintln!("skipped: Scala Native libraries are not in the Coursier cache");
    }
    let sources = root().join("tests/jvm").join(name);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let cache = dir.join("cache");
    std::fs::create_dir_all(&dir).expect("a directory");
    let _ = std::fs::remove_dir_all(cache.join("scripts"));
    let jar = dir.join("macros.jar");
    compile_jar(&sources.join("Macros.scala"), &jar);

    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo"));
    scivolo.env("SCIVOLO_TIMEOUT", RUN_TIMEOUT_SECS).env("SCIVOLO_CACHE", &cache).arg("--cp").arg(&jar);
    let run = scivolo.arg(sources.join(format!("{name}.scala"))).output().expect("running scivolo");
    let check = std::fs::read_to_string(sources.join(format!("{name}.check"))).expect("the check");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check, "{}", String::from_utf8_lossy(&run.stderr));
}

#[test]
fn quote_patterns_match_calls_with_inferred_type_arguments() {
    prints_the_check("quotepatterns");
}

#[test]
fn back_quoted_names_in_patterns_of_macros_are_stable_identifiers() {
    prints_the_check("stablepatterns");
}

#[test]
fn back_quoted_names_in_patterns_of_quotes_and_inline_methods_are_stable_identifiers() {
    prints_the_check("inlinedidentifiers");
}

#[test]
fn quote_patterns_define_their_type_variables() {
    prints_the_check("quotetypevariables");
}

#[test]
fn wildcard_patterns_are_trees_for_macros() {
    prints_the_check("wildcardtrees");
}

#[test]
fn conditionals_of_spliced_branches_have_the_type_of_the_branches() {
    prints_the_check("filledholetypes");
}

#[test]
fn macros_select_members_hidden_by_private_parameters() {
    prints_the_check("inheritedparameters");
}

#[test]
fn classes_of_the_empty_package_have_it_as_prefix_and_owner() {
    prints_the_check("ownerprefixes");
}

#[test]
fn macros_see_the_types_spliced_into_quotes() {
    prints_the_check("splicedquotetypes");
}

#[test]
fn inline_methods_that_match_quote_patterns_expand_in_macros() {
    prints_the_check("inlinequotepatterns");
}

/// `String.valueOf(x)` for an `x: T` or `Int` was an error in the VM.
#[test]
fn macros_pass_any_value_to_object_parameters_of_jdk_methods() {
    prints_the_check("javaobjectargs");
}

/// `Inlined.apply` was refused (#1409).
#[test]
fn macros_build_inlined_calls_again() {
    prints_the_check("rebuiltinlined");
}

/// `([V] => (v: V) => v).apply[Int](2)` in a quote was an E007 (#1410).
#[test]
fn quotes_apply_polymorphic_function_literals() {
    prints_the_check("polyliteralquotes");
}

/// A list mapped through a method with a `Quotes` parameter was of a union type (#1412).
#[test]
fn results_that_refer_to_using_parameters_take_the_arguments_type() {
    prints_the_check("dependentusing");
}

/// `x.select(m)` with `m` of a subclass of `x`'s type that the macro makes cast `x` to that class (#1399).
#[test]
fn macros_select_members_of_a_made_subclass_on_a_value_of_the_parent() {
    prints_the_check("receivermembers");
}

/// Inside the object of an opaque type its class is that of its right-hand side (#1404).
#[test]
fn macros_see_the_class_of_an_opaque_type_in_its_object() {
    prints_the_check("opaqueclasssymbol");
}
