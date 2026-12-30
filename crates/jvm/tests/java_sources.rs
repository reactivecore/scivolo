//! tests/jvm/javasources: Scala and Java sources compiled in one scivolo-jvm run, the Java ones
//! by javac against the Scala classes, and run on `java -Xverify:all`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn output(command: &mut Command) -> Output {
    command.output().unwrap_or_else(|e| panic!("{command:?}: {e}"))
}

fn run(command: &mut Command) -> String {
    let out = output(command);
    assert!(out.status.success(), "{command:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// scivolo-jvm compiling the files of tests/jvm/javasources/`dir` into tmp/jvm-test/javasources-`dir`,
/// returned with the command; none if java or javac is missing.
fn scivolo(dir: &str) -> Option<(Command, PathBuf)> {
    if ["java", "javac"].into_iter().any(|tool| Command::new(tool).arg("--version").output().is_err()) {
        eprintln!("no java or javac on the PATH: skipped");
        return None;
    }
    let out = root().join("tmp/jvm-test").join(format!("javasources-{dir}"));
    let _ = std::fs::remove_dir_all(&out);
    let sources = root().join("tests/jvm/javasources").join(dir);
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(&sources).expect("the sources").map(|e| e.expect("an entry").path()).collect();
    files.sort();
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    scivolo.arg("-d").arg(&out).args(files);
    Some((scivolo, out))
}

#[test]
fn scala_and_java_sources_that_use_each_other_compile_and_run() {
    runs_as_checked("mixed", "mixed.javasources", "javasources.check");
}

/// Java text blocks with Java's whitespace, meta-annotations through type aliases, and members of
/// package-private Java classes through public subclasses.
#[test]
fn java_text_blocks_alias_meta_annotations_and_package_private_receivers_run() {
    runs_as_checked("access", "Access", "access.check");
}

/// Assignments to Java fields of a value read through a case class getter.
#[test]
fn java_fields_assigned_through_getters_call_the_getters() {
    runs_as_checked("fieldassign", "fieldassign", "fieldassign.check");
}

/// Lists inferred from instances of static nested Java classes passed to Java methods.
#[test]
fn inferred_types_of_static_nested_java_classes_conform_to_java_s() {
    runs_as_checked("staticnested", "Main", "staticnested.check");
}

/// Java classes whose signatures, bounds and parents name classes nested in a Scala object of the
/// run, or inherited from a Scala class's parents, imported by the Scala files that define and use
/// them, compile in each rotation of the files, sorted and reversed, and print dotty's output.
#[test]
fn java_classes_naming_nested_scala_classes_compile_in_any_file_order() {
    let names = ["A.scala", "Builder.java", "In.java", "Inherits.java", "Sub.java", "Z.scala"];
    runs_in_each_rotation("cyclic", &names, "cyclic.Cyclic");
}

/// Members of nested Scala classes are selected from the results and fields of Java classes before
/// the object or class they are nested in is typed.
#[test]
fn members_of_nested_scala_classes_are_selected_from_java_results_in_any_file_order() {
    runs_in_each_rotation("selected", &["Maker.java", "Use.scala", "Z.scala"], "selected.Selected");
}

/// A Java class names classes it inherits from a Scala class whose parents are still being typed,
/// rather than those of its package.
#[test]
fn java_classes_name_inherited_classes_of_scala_classes_being_completed() {
    let names = ["A.scala", "J1.java", "J2.java", "J3.java", "Text.java", "Z.scala"];
    runs_in_each_rotation("completing", &names, "completing.Completing");
}

/// A Java class names Scala classes whose own names contain `$`, a top-level one and one of an
/// object it imports, in each file order (#1158).
#[test]
fn java_classes_name_scala_classes_with_a_dollar_sign_in_any_file_order() {
    runs_in_each_rotation("dollarnames", &["A.scala", "J.java", "M.scala"], "m.dollarnames");
}

/// Compiles the files `names` of tests/jvm/javasources/`dir` in each rotation, sorted and reversed,
/// runs `main` on `java -Xverify:all` and compares its output with `dir`'s check.
fn runs_in_each_rotation(dir: &str, names: &[&str], main: &str) {
    let Some((_, out)) = scivolo(dir) else { return };
    let sources = root().join("tests/jvm/javasources").join(dir);
    let mut files: Vec<PathBuf> = names.iter().map(|f| sources.join(f)).collect();
    let check = std::fs::read_to_string(sources.with_extension("check")).expect("the check");
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    for _ in 0..2 {
        for _ in 0..files.len() {
            files.rotate_left(1);
            let _ = std::fs::remove_dir_all(&out);
            run(Command::new(env!("CARGO_BIN_EXE_scivolo-jvm")).arg("-d").arg(&out).args(&files));
            let classpath = format!("{}:{}", out.display(), library.display());
            let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]));
            assert_eq!(stdout, check, "{files:?}");
        }
        files.reverse();
    }
}

/// Compiles tests/jvm/javasources/`dir`, runs `main` on `java -Xverify:all` and compares its
/// output with tests/jvm/javasources/`check`.
fn runs_as_checked(dir: &str, main: &str, check: &str) {
    let Some((mut scivolo, out)) = scivolo(dir) else { return };
    run(&mut scivolo);
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]));
    let check = std::fs::read_to_string(root().join("tests/jvm/javasources").join(check)).expect("the check");
    assert_eq!(stdout, check);
}

/// The compilation group of test source `path` as dotty's run tests number them: the number after
/// the last `_` of its stem, else 0.
fn group(path: &Path) -> u32 {
    let stem = path.file_stem().and_then(|s| s.to_str()).expect("a file name");
    stem.rsplit_once('_').and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

/// The run tests under tests/jvm/javasources/runs, dotty's tests/run with Java sources among them,
/// compile and their `Test` prints its `<name>.check`, or nothing: earlier groups, Java only, by
/// javac, the last by scivolo-jvm.
#[test]
fn run_tests_with_java_sources_print_their_check() {
    if ["java", "javac"].into_iter().any(|tool| Command::new(tool).arg("--version").output().is_err()) {
        eprintln!("no java or javac on the PATH: skipped");
        return;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let tests = root().join("tests/jvm/javasources/runs");
    let mut names: Vec<String> = std::fs::read_dir(&tests)
        .expect("the tests")
        .map(|e| e.expect("an entry").file_name().into_string().expect("a name"))
        .collect();
    names.sort();
    in_parallel(&names, |name| {
        let out = root().join("tmp/jvm-test/javasources-runs").join(name);
        let _ = std::fs::remove_dir_all(&out);
        let mut files: Vec<PathBuf> = std::fs::read_dir(tests.join(name))
            .expect("the sources")
            .map(|e| e.expect("an entry").path())
            .collect();
        files.retain(|f| f.extension().is_some_and(|e| e == "java" || e == "scala"));
        files.sort();
        let last = files.iter().map(|f| group(f)).max().expect("sources");
        let (earlier, last): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|f| group(f) < last);

        let classes = out.join("classes");
        let earlier_classes = out.join("earlier");
        let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        if !earlier.is_empty() {
            run(Command::new("javac").arg("-d").arg(&earlier_classes).args(&earlier));
            scivolo.arg("--cp").arg(&earlier_classes);
        }
        run(scivolo.arg("-d").arg(&classes).args(&last));

        let classpath = format!("{}:{}:{}", classes.display(), earlier_classes.display(), library.display());
        let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Test"]));
        let check =
            std::fs::read_to_string(tests.join(name).join(format!("{name}.check"))).unwrap_or_default();
        assert_eq!(stdout, check, "{name}");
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

/// With an output jar, javac's classes of the Java sources go into the jar with the Scala ones.
#[test]
fn java_sources_compile_into_an_output_jar() {
    if ["java", "javac"].into_iter().any(|tool| Command::new(tool).arg("--version").output().is_err()) {
        eprintln!("no java or javac on the PATH: skipped");
        return;
    }
    let dir = root().join("tests/jvm/javasources/runs/named-args");
    let out = root().join("tmp/jvm-test/javasources-jar");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("the output directory");
    let jar = out.join("out.jar");
    let sources = [dir.join("Greeter.java"), dir.join("Test.scala")];
    run(Command::new(env!("CARGO_BIN_EXE_scivolo-jvm")).arg("-d").arg(&jar).args(&sources));
    assert!(!out.join("out.javac").exists(), "javac's directory removed");
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", jar.display(), library.display());
    let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Test"]));
    let check = std::fs::read_to_string(dir.join("named-args.check")).expect("the check");
    assert_eq!(stdout, check);
}

/// Without javac on the PATH the Scala classes are written and the Java sources only read, as
/// dotty does, with a warning.
#[test]
fn java_sources_without_javac_are_only_read() {
    let dir = root().join("tests/jvm/javasources/runs/named-args");
    let out = root().join("tmp/jvm-test/javasources-no-javac");
    let _ = std::fs::remove_dir_all(&out);
    let empty = root().join("tmp/jvm-test/empty-path");
    std::fs::create_dir_all(&empty).expect("an empty directory");
    let sources = [dir.join("Greeter.java"), dir.join("Test.scala")];
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let result = output(scivolo.env("PATH", &empty).arg("-d").arg(&out).args(&sources));
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success() && stderr.contains("no javac on the PATH"), "{stderr}");
    assert!(out.join("Test.class").exists() && !out.join("Greeter.class").exists());
}

/// The varargs forwarders of methods with repeated parameters bounded by `Int` and `Double` wrap
/// their arrays as dotty's do, by `wrapIntArray` and `wrapDoubleArray`.
#[test]
fn varargs_forwarders_wrap_primitive_bounds_by_their_primitive() {
    let out = root().join("tmp/jvm-test/varargs-bounds");
    let _ = std::fs::remove_dir_all(&out);
    let source = root().join("tests/jvm/javasources/runs/varargs-bounds/bounds.scala");
    run(Command::new(env!("CARGO_BIN_EXE_scivolo-jvm")).arg("-d").arg(&out).arg(source));
    let class = std::fs::read(out.join("Bounds.class")).expect("Bounds.class");
    for wrap in ["wrapIntArray", "wrapDoubleArray"] {
        assert!(class.windows(wrap.len()).any(|w| w == wrap.as_bytes()), "{wrap} in Bounds.class");
    }
}

#[test]
fn a_private_constructor_is_reported_as_inaccessible() {
    let Some((mut scivolo, _)) = scivolo("private") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    let message = "private constructor Only can only be accessed from class Only in package hidden.";
    assert!(!refused.status.success() && stderr.contains(message), "{stderr}");
}

/// A member of a package-private Java class selected through a Scala trait extending it, outside
/// the package, is refused (dotty: "Unable to emit reference to method foo in class A").
#[test]
fn a_member_of_an_inaccessible_java_class_through_a_trait_is_refused() {
    let Some((mut scivolo, _)) = scivolo("traitaccess") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success() && stderr.contains("B.scala:11:"), "{stderr}");
}

/// A protected Java method called on `this` in a concrete trait method is refused (dotty: "method
/// bar accesses protected method foo inside a concrete trait method").
#[test]
fn a_protected_java_method_in_a_trait_method_is_refused() {
    let Some((mut scivolo, _)) = scivolo("traitprotected") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success() && stderr.contains("protected Java members"), "{stderr}");
}

/// A Scala `String*` method does not implement an abstract Java method taking `String[]` (dotty:
/// E231).
#[test]
fn a_scala_repeated_parameter_does_not_implement_a_java_array_parameter() {
    let Some((mut scivolo, _)) = scivolo("arrayimpl") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success() && stderr.contains("class ArrImpl needs to be abstract"), "{stderr}");
}

/// A lambda is not converted to a Java SAM type whose method has a repeated parameter, neither
/// as the expected type nor as an overload's (dotty: E007, found `(Int, Seq[String]) => String`).
#[test]
fn a_lambda_does_not_implement_a_java_varargs_method() {
    let Some((mut scivolo, _)) = scivolo("varargssam") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    let at = |place: &str| stderr.contains(&format!("varargssam/{place}"));
    assert!(!refused.status.success() && at("varargssam.scala:4:") && at("overloaded.scala:7:"), "{stderr}");
}

/// A Java abstract class whose only constructor is private is no SAM type: a lambda is not
/// converted to it.
#[test]
fn a_private_constructor_makes_no_sam_class() {
    let Some((mut scivolo, _)) = scivolo("privatesam") else { return };
    let refused = output(&mut scivolo);
    assert!(!refused.status.success(), "{}", String::from_utf8_lossy(&refused.stdout));
}

/// A `final val` alias of a Java enum constant keeps its singleton type, one of another static
/// field of the enum's type is widened to the enum (dotty's `isJavaEnumValue`): only the second
/// ascription is rejected.
#[test]
fn only_enum_constants_keep_their_singleton_type() {
    let Some((mut scivolo, _)) = scivolo("enumfield") else { return };
    let rejected = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(!rejected.status.success() && stderr.contains("enumfield.scala:5:"), "{stderr}");
    assert!(!stderr.contains("enumfield.scala:3:"), "{stderr}");
}

/// A class both a Java and a Scala source define is refused before anything is written, as dotty
/// does ("C is already defined").
#[test]
fn a_class_of_both_java_and_scala_sources_is_refused() {
    let Some((mut scivolo, out)) = scivolo("clash") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success() && stderr.contains("q.C is already defined"), "{stderr}");
    assert!(!out.exists(), "nothing written");
}

/// Under explicit nulls, a `@Nullable` method of a Java source compiled alongside returns
/// `String | Null`, which is not a `String`, as dotty's Namer types it.
#[test]
fn a_nullable_method_of_a_java_source_is_not_a_string() {
    let Some((mut scivolo, _)) = scivolo("nullable") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success() && stderr.contains("nullable.scala:7:"), "{stderr}");
}

/// The sum mirror of an enum of a Java source type checks, as dotty's does.
#[test]
fn a_sum_mirror_of_a_java_enum_type_checks() {
    runs_as_checked("enummirror", "enummirror", "enummirror.check");
}

/// The sum mirror of an enum of a Java source is dotty's erasure error: its companion is no value.
#[test]
fn a_sum_mirror_of_a_java_source_enum_is_not_a_value() {
    let Some((mut scivolo, _)) = scivolo("enummirrorsummon") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    let error = "enummirrorsummon.scala:6:39: Java defined class Color is not a value";
    assert!(!refused.status.success() && stderr.contains(error), "{stderr}");
}

#[test]
fn a_receiver_parameter_is_refused_by_name() {
    let Some((mut scivolo, _)) = scivolo("refused") else { return };
    let refused = output(&mut scivolo);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success() && stderr.contains("does not support a receiver parameter"),
        "{stderr}"
    );
}

/// Type arguments of a Scala class in Java signatures are checked against its bounds (dotty's
/// `tests/neg/java-wrong-bounds`): `D<String>` for `class D[T >: A]` is an E057 error, `D<A>`,
/// `D<B>`, `D<Object>` and `D<?>` are not, nor are applications nested in a method's signature,
/// as `List<D<String>>` and `D<String>[]`. Each error is at its argument in the Java file, as
/// dotty's.
#[test]
fn java_signatures_with_type_arguments_outside_scala_bounds_are_e057_errors() {
    let Some((mut wrong, _)) = scivolo("wrongbounds") else { return };
    let rejected = output(&mut wrong);
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    let error = "Type argument String does not conform to lower bound A";
    let object = "Type argument Object does not conform to upper bound Comparable[Object]";
    assert!(!rejected.status.success() && stderr.contains(error) && stderr.contains(object), "{stderr}");
    for at in ["1:27", "7:18", "11:24", "13:29", "15:29"] {
        assert!(stderr.contains(&format!("J_2.java:{at}: {error}")), "{at}: {stderr}");
    }
    assert!(stderr.contains(&format!("J_2.java:17:29: {object}")), "{stderr}");
    let Some((mut right, _)) = scivolo("rightbounds") else { return };
    run(&mut right);
}

/// The E057 errors of type arguments in Java sources are at dotty 3.9.0's positions behind
/// Unicode escapes and non-ASCII comments, in each of several Java files.
#[test]
fn java_bound_errors_are_placed_behind_escapes_in_each_java_file() {
    let Some((mut wrong, _)) = scivolo("wrongboundsescaped") else { return };
    let rejected = output(&mut wrong);
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(!rejected.status.success(), "{stderr}");
    for at in ["J_2.java:2:37", "J_2.java:3:29", "J_2.java:4:42"] {
        assert!(stderr.contains(&format!("{at}: Type argument String does not conform")), "{at}: {stderr}");
    }
    assert!(stderr.contains("K_2.java:1:27: Type argument Integer does not conform"), "{stderr}");
}

/// A match on a Java enum is checked by its constants: E121 for a last wildcard after all of them,
/// E029 where one is missing (#1430).
#[test]
fn matches_on_the_constants_of_a_java_enum() {
    let dir = root().join("tmp/jvm-test/java-enum-matches");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let source = dir.join("Matches.scala");
    let text = "import java.nio.file.StandardCopyOption as S
def f(x: S) = x match { case S.REPLACE_EXISTING => 0; case S.COPY_ATTRIBUTES | S.ATOMIC_MOVE => 1; case _ => 2 }
def g(x: S) = x match { case S.REPLACE_EXISTING => 0; case _ => 2 }
def h(x: S) = x match { case S.REPLACE_EXISTING => 0; case S.COPY_ATTRIBUTES => 1 }
";
    std::fs::write(&source, text).expect("the source");

    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let result = output(scivolo.arg("-d").arg(dir.join("out")).arg(&source));
    let stderr = String::from_utf8_lossy(&result.stderr);
    let warnings: Vec<&str> = stderr.lines().filter(|l| l.contains("Matches.scala:")).collect();
    assert!(result.status.success(), "{stderr}");
    assert_eq!(warnings.len(), 2, "{stderr}");
    assert!(warnings[0].contains("Matches.scala:2:") && stderr.contains("Unreachable case except for null"));
    assert!(warnings[1].contains("Matches.scala:4:") && stderr.contains("match may not be exhaustive"));
}
