//! Macro implementations read from TASTy that name classes the macro VM has no code of: JDK
//! classes Scala Native's javalib lacks, and members of dotty's compiler.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `sources` into tmp/jvm-test/`name` with `options`.
fn compile(name: &str, sources: &[(&str, &str)], options: &[&str]) -> (PathBuf, Output) {
    let dir = root().join("tmp/jvm-test").join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.env("SCIVOLO_CACHE", dir.join("cache")).args(options).arg("-d").arg(dir.join("out"));
    for (file, code) in sources {
        std::fs::write(dir.join(file), code).expect("writing");
        command.arg(dir.join(file));
    }
    (dir, command.output().expect("running scivolo-jvm"))
}

/// Runs object `main` of the classes in `dir`/out on the JVM and gives what it prints, if there
/// is a java.
fn printed(dir: &Path, main: &str) -> Option<String> {
    Command::new("java").arg("-version").output().ok()?;
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", dir.join("out").display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]).output();
    Some(String::from_utf8_lossy(&run.expect("running java").stdout).into_owned())
}

/// Checks that a call of macro `impl_`, whose body is `body`, is refused naming
/// `java.time.Duration`.
fn refuses_duration(name: &str, body: &str) {
    refuses(name, body, "java.time.Duration, which Scala Native's javalib lacks");
}

/// Checks that a call of macro `impl_`, whose body is `body`, is refused as `refusal`.
fn refuses(name: &str, body: &str, refusal: &str) {
    let lib = format!(
        "package lib\nimport java.time.Duration\nimport scala.quoted.*\nobject M:\n  \
         inline def run: Long = ${{ impl }}\n  def impl(using Quotes): Expr[Long] = Expr({body})\n"
    );
    let (lib_dir, compiled) = compile(&format!("{name}-lib"), &[("M.scala", &lib)], &[]);
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));

    let code = "object U:\n  def main(args: Array[String]): Unit = println(lib.M.run)\n";
    let out = lib_dir.join("out");
    let (dir, compiled) = compile(name, &[("U.scala", code)], &["--cp", &out.to_string_lossy()]);
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(!compiled.status.success() && stderr.contains(refusal), "{stderr}");
    let _ = std::fs::remove_dir_all(&lib_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_macro_running_a_jdk_class_javalib_lacks_is_refused() {
    refuses_duration("jdk-static", "Duration.ofSeconds(5).getSeconds");
}

#[test]
fn a_macro_catching_the_missing_jdk_class_is_refused() {
    refuses_duration("jdk-caught", "try Duration.ofSeconds(5).getSeconds catch case _: Throwable => -1L");
}

#[test]
fn a_macro_testing_for_a_jdk_class_javalib_lacks_is_refused() {
    refuses_duration("jdk-tested", "(List(1): Any) match { case _: Duration => 1L; case _ => 2L }");
}

/// The JDK's declarations give `Character` a `toTitleCase` javalib has no code of: dotty prints
/// `A`, the missing method is refused, not caught as an error of the macro.
#[test]
fn a_macro_catching_a_missing_jdk_member_is_refused() {
    let body = "try Character.toTitleCase('a').toLong catch case _: Throwable => -1L";
    refuses("jdk-member", body, "a member of java.lang.Character that its library lacks");
}

/// Compiles a call of `retain.`call`.isSet` of tests/macros/lib/retaintrees.jar with `options`.
fn retains(name: &str, call: &str, options: &[&str]) -> (PathBuf, Output) {
    let code = format!("object U:\n  def main(args: Array[String]): Unit = println(retain.{call}.isSet)\n");
    let jar = root().join("tests/macros/lib/retaintrees.jar");
    compile(name, &[("U.scala", &code)], &[&["--cp", &jar.to_string_lossy()], options].concat())
}

/// The quirk `enumeratum` answers the value of `-Yretain-trees`.
#[test]
fn a_macro_asking_dotty_s_context_for_retained_trees_gets_the_option() {
    for (name, options, expected) in
        [("retain-set", &["--scalac-option=-Yretain-trees"][..], "true\n"), ("retain-unset", &[], "false\n")]
    {
        let (dir, compiled) = retains(name, "RetainTrees", options);
        assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
        if let Some(out) = printed(&dir, "U") {
            assert_eq!(out, expected);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn other_members_of_dotty_s_compiler_are_refused() {
    let other = "selection of an unknown member read from TASTy (retain.OtherOption$.isSetImpl)";
    let off = "unresolved reference read from TASTy (retain.RetainTrees$.isSetImpl)";
    for (name, call, options, refusal) in [
        ("retain-other", "OtherOption", &[][..], other),
        ("retain-off", "RetainTrees", &["--no-quirk=enumeratum"], off),
    ] {
        let (dir, compiled) = retains(name, call, options);
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        assert!(!compiled.status.success() && stderr.contains(refusal), "{stderr}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
