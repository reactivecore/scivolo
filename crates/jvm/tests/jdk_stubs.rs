//! The JDK declarations of libs/jdk-stubs compiled as `just jdk-stubs` compiles them, and sources
//! that define classes of JDK names.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const DECLARATIONS: &str = "jdk-declarations/";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("the workspace")
}

/// Runs scivolo-jvm with `options` on `files` from the workspace, into tmp/jvm-test/`name`.
fn scivolo(name: &str, options: &[&str], files: &[PathBuf]) -> (PathBuf, Output) {
    let out = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&out);
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let run = run.current_dir(root()).args(options).arg("-d").arg(&out).args(files).output();
    (out, run.expect("running scivolo-jvm"))
}

/// Runs `scivolo` on a file of `code`.
fn compiled(name: &str, options: &[&str], code: &str) -> Output {
    let source = root().join("tmp/jvm-test").join(format!("{name}.scala"));
    std::fs::create_dir_all(source.parent().expect("a directory")).expect("tmp/jvm-test");
    std::fs::write(&source, code).expect("writing the source");
    scivolo(name, options, &[source]).1
}

/// Reads the files of jar `libs/name` by path, without the directory of the JDK declarations.
fn jar(name: &str) -> BTreeMap<PathBuf, Vec<u8>> {
    let file = std::fs::File::open(root().join("libs").join(name)).expect("a checked-in jar");
    let mut zip = zip::ZipArchive::new(file).expect("a jar");
    let entries = zip.len();
    let read = |i| {
        let mut entry = zip.by_index(i).expect("an entry");
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("its bytes");
        let path = entry.name().expect("its name").to_string();
        (PathBuf::from(path.strip_prefix(DECLARATIONS).unwrap_or(&path)), bytes)
    };
    (0..entries).map(read).collect()
}

/// Reads the files under `dir` by their paths from `base`.
fn files(base: &Path, dir: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).expect("a directory") {
        let path = entry.expect("an entry").path();
        match path.is_dir() {
            true => files(base, &path, found),
            false => {
                let name = path.strip_prefix(base).expect("a path in it").to_owned();
                found.insert(name, std::fs::read(&path).expect("its bytes"));
            }
        }
    }
}

#[test]
fn the_jdk_stubs_compile_to_the_checked_in_tasty() {
    let dir = Path::new("libs/jdk-stubs");
    let entries = std::fs::read_dir(root().join(dir)).expect("libs/jdk-stubs");
    let mut sources: Vec<PathBuf> = entries.map(|e| dir.join(e.expect("an entry").file_name())).collect();
    sources.sort();
    let (out, run) = scivolo("jdkstubs", &["--tasty-only"], &sources);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    let mut written = BTreeMap::new();
    files(&out, &out, &mut written);
    let mut checked_in = jar("jdk-stubs.jar");
    checked_in.extend(jar("jdk-declarations.jar"));
    assert!(written.keys().eq(checked_in.keys()), "{:?}", written.keys());
    for (name, bytes) in &written {
        assert!(*bytes == checked_in[name], "{name:?} differs from the checked-in jar's");
    }
}

#[test]
fn a_class_of_a_jdk_name_replaces_the_jdk_s() {
    let code = "package java.util {\n  trait Enumeration[E]\n  \
                class User { def a(e: Enumeration[String]): java.util.Enumeration[String] = e }\n}\n";
    let run = compiled("jdknamed", &[], code);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

#[test]
fn a_package_private_jdk_constructor_is_inaccessible_elsewhere() {
    let code = "object P { val p = new java.lang.reflect.Parameter(\"a\", 1, null, 2) }\n";
    let run = compiled("jdkconstructor", &[], code);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    let why = "private[reflect] constructor Parameter can only be accessed from package java.lang.reflect in package java.lang.";
    assert!(stderr.contains(why), "{stderr}");
}

/// `@native` methods without a body of classes compile, with a body (E066) or in a trait (E159)
/// they are rejected, also where only TASTy is written.
#[test]
fn native_methods_have_no_body_and_belong_to_classes() {
    let accepted = "abstract class N { @native def f(): Int }\n";
    for flags in [&["--tasty-only"][..], &[]] {
        assert!(compiled("native", flags, accepted).status.success());
        for code in ["class N { @native def f(): Int = 1 }\n", "trait N { @native def f(): Int }\n"] {
            assert!(!compiled("native", flags, code).status.success(), "{code}");
        }
    }
}

/// A declaration is checked for its owner and modifiers unless an annotation resolves to
/// `scala.native`, whatever its written name; a `@native` value stays abstract.
#[test]
fn native_declarations_are_known_by_their_resolved_annotation() {
    let user = "package u\nclass native extends scala.annotation.StaticAnnotation\n";
    let accepted = [
        "import scala.native as n\nobject N { @n private def f(): Int }\n".to_owned(),
        format!("{user}abstract class N {{ @native def f(): Int }}\n"),
    ];
    for code in &accepted {
        let out = compiled("native-names", &[], code);
        assert!(out.status.success(), "{code}\n{}", String::from_utf8_lossy(&out.stderr));
    }
    let rejected = [
        (format!("{user}object N {{ @native def f(): Int }}\n"), "only classes can have declared"),
        ("class N { @native val x: Int }\n".to_owned(), "needs to be abstract"),
    ];
    for (code, why) in &rejected {
        let out = compiled("native-names", &[], code);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && stderr.contains(why), "{code}\n{stderr}");
    }
}
