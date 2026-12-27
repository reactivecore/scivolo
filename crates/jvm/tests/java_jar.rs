//! tests/jvm/javajar compiled against a jar of the Java classes javac compiles from
//! tests/jvm/javajar/shapes, and run on `java -Xverify:all`.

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

/// Compiles tests/jvm/javajar/shapes into the jar `shapes.jar` of tmp/jvm-test/`dir`, which it
/// returns; none if the JDK's tools are missing.
fn shapes_jar(dir: &str) -> Option<PathBuf> {
    java_jar(dir, "shapes/Box.java", &[])
}

/// Compiles tests/jvm/javajar/`source` with javac's `flags` into the jar `shapes.jar` of
/// tmp/jvm-test/`dir`, which it returns; none if the JDK's tools are missing.
fn java_jar(dir: &str, source: &str, flags: &[&str]) -> Option<PathBuf> {
    let missing = |tool: &str| Command::new(tool).arg("--version").output().is_err();
    if ["java", "javac", "jar"].into_iter().any(missing) {
        eprintln!("no java, javac or jar on the PATH: skipped");
        return None;
    }
    let out = root().join("tmp/jvm-test").join(dir);
    let _ = std::fs::remove_dir_all(&out);
    let (classes, jar) = (out.join("java"), out.join("shapes.jar"));
    let source = root().join("tests/jvm/javajar").join(source);
    run(Command::new("javac").args(flags).args(["--release", "17", "-d"]).arg(&classes).arg(source));
    run(Command::new("jar").arg("cf").arg(&jar).arg("-C").arg(&classes).arg("."));
    Some(jar)
}

/// scivolo-jvm compiling tests/jvm/javajar/`name`.scala against `jar` into `out`.
fn scivolo(jar: &Path, out: &Path, name: &str) -> Command {
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let source = root().join("tests/jvm/javajar").join(format!("{name}.scala"));
    scivolo.arg("--cp").arg(jar).arg("-d").arg(out).arg(source);
    scivolo
}

/// Named arguments of methods of a class compiled with `javac -parameters`.
#[test]
fn method_parameters_of_class_files_name_parameters() {
    let Some(jar) = java_jar("javajar-params", "named/Named.java", &["-parameters"]) else { return };
    let compiled = jar.with_file_name("scala");
    run(&mut scivolo(&jar, &compiled, "namedparams"));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", compiled.display(), jar.display(), library.display());
    let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, "NamedParams"]));
    assert_eq!(stdout, "3\n7\n");
}

/// `MethodParameters` do not name the parameters of a class file's generic method.
#[test]
fn method_parameters_of_generic_methods_name_nothing() {
    let Some(jar) = java_jar("javajar-generic-params", "named/Named.java", &["-parameters"]) else { return };
    let run = scivolo(&jar, &jar.with_file_name("scala"), "namedgeneric").output().expect("scivolo-jvm");
    assert!(!run.status.success(), "named arguments of a generic Java method were accepted");
}

#[test]
fn a_java_jar_on_the_classpath_is_used() {
    let Some(jar) = shapes_jar("javajar") else { return };
    let compiled = jar.with_file_name("scala");
    run(&mut scivolo(&jar, &compiled, "javajar"));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", compiled.display(), jar.display(), library.display());
    let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, "shapes.Javajar"]));
    let check =
        std::fs::read_to_string(root().join("tests/jvm/javajar/javajar.check")).expect("javajar.check");
    assert_eq!(stdout, check);
}

/// tests/jvm/javajar/javaxjar.scala against a jar of `javax.*` classes the JDK lacks, one of them
/// in `javax.annotation`, a package the JDK's `javax.annotation.processing` is in, which still
/// comes from the JDK.
#[test]
fn javax_classes_of_a_jar_are_used() {
    let sourcepath = root().join("tests/jvm/javajar");
    let flags = ["-sourcepath", sourcepath.to_str().expect("a UTF-8 path")];
    let Some(jar) = java_jar("javajar-javax", "javax/fixture/Version.java", &flags) else { return };
    let compiled = jar.with_file_name("scala");
    run(&mut scivolo(&jar, &compiled, "javaxjar"));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", compiled.display(), jar.display(), library.display());
    let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, "JavaxJar"]));
    let check =
        std::fs::read_to_string(root().join("tests/jvm/javajar/javaxjar.check")).expect("javaxjar.check");
    assert_eq!(stdout, check);
}

/// The programs that use the Scala 2 class files of a jar (`just scala2-fixture`), each its
/// source, the jar and its main class: tests/jvm/javajar/scala2.scala by the class's path,
/// scala2_shadow.scala through a wildcard import that shadows `scala.StringBuilder`, and
/// tests/jvm/scala2: basics, members, shapes (higher-kinded type parameters, type lambdas of
/// refinements, type members, default, repeated and by-name parameters, existentials, annotated
/// types, nested objects, implicit classes, a package object, case classes), extends.scala and
/// mixins.scala extending Scala 2 classes and traits with methods, sized.scala one with a
/// method of an existential type, values.scala traits with a `var`, a `val` and a `lazy val`,
/// autoapply.scala calling Scala 2 methods with `()` without it, arrays.scala passing arrays of
/// generic, reference and primitive elements, valueclasses.scala using value classes (case,
/// implicit, generic, of an array, with a private value, with a universal trait) through their
/// extension methods, boxed in arrays, collections and generic calls, and matched by type,
/// universal.scala a class and a value class extending a Scala 2 universal trait, dependent.scala
/// calling methods of dependent method types (`rep.R`, `s.type`, implicit and in later lists) and
/// of singleton types of values and structural types, extractors.scala matching Scala 2 case classes (nested, generic,
/// repeated, value class), nested.scala creating, extending and matching classes, objects and
/// traits nested in classes and traits and calling methods of type projections (`Outer#Inner`),
/// secret.scala and memo.scala extending traits with a private `val` and a private `lazy val`,
/// supers.scala mixing in traits calling `super` (also `abstract override`).
const SCALA2_PROGRAMS: [(&str, &str, &str); 23] = [
    ("tests/jvm/scala2/supers/supers.scala", "tests/jvm/scala2/supers/supers.jar", "Supers"),
    ("tests/jvm/scala2/nested/nested.scala", "tests/jvm/scala2/nested/nested.jar", "Nested"),
    ("tests/jvm/scala2/mixins/secret.scala", "tests/jvm/scala2/mixins/mixins.jar", "SecretMain"),
    ("tests/jvm/scala2/mixins/memo.scala", "tests/jvm/scala2/mixins/mixins.jar", "MemoMain"),
    ("tests/jvm/javajar/scala2.scala", "tests/jvm/javajar/legacy/legacy.jar", "Scala2"),
    ("tests/jvm/javajar/scala2_shadow.scala", "tests/jvm/javajar/legacy/legacy.jar", "Scala2Shadow"),
    ("tests/jvm/scala2/basics/basics.scala", "tests/jvm/scala2/basics/basics.jar", "Basics"),
    ("tests/jvm/scala2/members/members.scala", "tests/jvm/scala2/members/members.jar", "Members"),
    ("tests/jvm/scala2/shapes/shapes.scala", "tests/jvm/scala2/shapes/shapes.jar", "Shapes"),
    ("tests/jvm/scala2/basics/extends.scala", "tests/jvm/scala2/basics/basics.jar", "Extends"),
    ("tests/jvm/scala2/mixins/mixins.scala", "tests/jvm/scala2/mixins/mixins.jar", "Mixins"),
    ("tests/jvm/scala2/mixins/sized.scala", "tests/jvm/scala2/mixins/mixins.jar", "SizedMain"),
    ("tests/jvm/scala2/mixins/values.scala", "tests/jvm/scala2/mixins/mixins.jar", "Values"),
    ("tests/jvm/scala2/autoapply/autoapply.scala", "tests/jvm/scala2/autoapply/autoapply.jar", "AutoApply"),
    ("tests/jvm/scala2/arrays/arrays.scala", "tests/jvm/scala2/arrays/arrays.jar", "Arrays"),
    (
        "tests/jvm/scala2/valueclasses/valueclasses.scala",
        "tests/jvm/scala2/valueclasses/valueclasses.jar",
        "ValueClasses",
    ),
    (
        "tests/jvm/scala2/valueclasses/universal.scala",
        "tests/jvm/scala2/valueclasses/valueclasses.jar",
        "Universal",
    ),
    ("tests/jvm/scala2/dependent/dependent.scala", "tests/jvm/scala2/dependent/dependent.jar", "Dependent"),
    (
        "tests/jvm/scala2/extractors/extractors.scala",
        "tests/jvm/scala2/extractors/extractors.jar",
        "Extractors",
    ),
    (
        "tests/jvm/scala2/implicitmacros/implicitmacros.scala",
        "tests/jvm/scala2/implicitmacros/implicitmacros.jar",
        "ImplicitMacros",
    ),
    (
        "tests/jvm/scala2/implicitmacros/ignored.scala",
        "tests/jvm/scala2/implicitmacros/implicitmacros.jar",
        "Ignored",
    ),
    ("tests/jvm/scala2/paths/paths.scala", "tests/jvm/scala2/paths/paths.jar", "PathTypes"),
    (
        "tests/jvm/scala2/intersections/intersections.scala",
        "tests/jvm/scala2/intersections/intersections.jar",
        "Intersections",
    ),
];

/// scivolo-jvm compiles the `SCALA2_PROGRAMS` against their jars, read from the classes' Scala 2
/// pickles, and each prints on `java -Xverify:all` what its `.check` file holds, dotty's output
/// (intersections.scala, on which dotty's class fails, Scala 2's, upstream entry 174);
/// skipped without java.
#[test]
fn scala2_class_files_are_read() {
    if Command::new("java").arg("--version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    in_parallel(&SCALA2_PROGRAMS, |&(source, jar, main)| {
        let (source, jar) = (root().join(source), root().join(jar));
        let out = root().join("tmp/jvm-test/scala2").join(main);
        let _ = std::fs::remove_dir_all(&out);
        let scivolo = env!("CARGO_BIN_EXE_scivolo-jvm");
        run(Command::new(scivolo).arg("--cp").arg(&jar).arg("-d").arg(&out).arg(&source));
        let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
        let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]));
        let check = std::fs::read_to_string(source.with_extension("check")).expect("a .check file");
        assert_eq!(stdout, check, "{main}");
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

/// scivolo-jvm refuses the programs of tests/jvm/scala2 that use what it does not read of the
/// Scala 2 classes of their jars, by name: refused/nested_refused.scala uses an object whose
/// parent was entered while a refused class (with an implicit member not read) was and refers to
/// it; refused/existential.scala calls a method of an existential type dotty approximates,
/// refused/structural.scala one of a structural type with a method taking parameters;
/// refused/private_within.scala a member
/// `private[refused]`, which dotty rejects; effect.scala extends a trait with a `val` of type
/// `Unit` whose getter Scala 2 erases to `()V` (dotty's class lacks it: `NoSuchMethodError`);
/// macros.scala and implicitmacros/calls.scala call Scala 2 macros, implicitmacros/missing.scala
/// and view.scala have only a macro as implicit, overriding.scala overrides one and
/// paths/mixed.scala mixes the type members of two values, which dotty rejects too;
/// implicitmacros/needyview.scala needs a macro view whose implicit argument is ambiguous, which
/// dotty rejects too; implicitmacros/ignoredimplicit.scala finds an implicit macro under `-Xignore-scala2-macros`; and
/// guard.scala and value.scala call a method and a value class's extension method whose erasure
/// its class file lacks (`just scala2-fixture` swaps the objects' class files).
#[test]
fn scala2_constructs_not_read_are_refused_by_name() {
    let refusals = [
        (
            "refused/nested_refused",
            "Scala 2 class file `refused.A` of a jar: refers to the refused `refused.B`",
        ),
        ("refused/existential", "`refused.Lib$.fbounded` of a jar: an existential type that is no wildcard"),
        ("refused/structural", "`refused.Lib$.struct` of a jar: a structural method `apply`"),
        (
            "refused/private_within",
            "private[refused] method secret can only be accessed from package refused.",
        ),
        (
            "mixins/effect",
            "Scala 2 member `mixins.Effect.done` of a jar: erased as `done()Lscala/runtime/BoxedUnit;`, \
             not in the class file `mixins/Effect`",
        ),
        ("macros/macros", "macros.scala:2:48: Scala 2 macro cannot be used in Dotty."),
        ("implicitmacros/calls", "calls.scala:5:12: Scala 2 macro cannot be used in Dotty."),
        ("implicitmacros/calls", "calls.scala:6:12: Scala 2 macro cannot be used in Dotty."),
        ("implicitmacros/calls", "calls.scala:7:12: Scala 2 macro cannot be used in Dotty."),
        ("implicitmacros/calls", "calls.scala:8:24: Scala 2 macro cannot be used in Dotty."),
        ("implicitmacros/calls", "calls.scala:10:19: Scala 2 macro cannot be used in Dotty."),
        ("implicitmacros/needyview", "the candidates are ambiguous"),
        (
            "implicitmacros/missing",
            "missing.scala:4:65: No given instance of type implicitmacros.Only[Int] was found",
        ),
        ("implicitmacros/view", "view.scala:6:20: Found:    (3 : Int)"),
        (
            "implicitmacros/overriding",
            "cannot be used here - only Scala-2 macros can override Scala-2 macros",
        ),
        ("implicitmacros/ignoredimplicit", "implicit Scala 2 macro under -Xignore-scala2-macros"),
        ("paths/mixed", "Found:    pair.right.T\nRequired: pair.left.T"),
        ("paths/mixed", "Found:    pair.left.T\nRequired: paths.Fixed.cell.T"),
        (
            "guard/guard",
            "Scala 2 member `guard.O$.f` of a jar: erased as `f(I)I`, not in the class file `guard/O$`",
        ),
        (
            "guard/value",
            "Scala 2 member `guard.V$.g$extension` of a jar: erased as `g$extension(II)I`, \
             not in the class file `guard/V$`",
        ),
    ];
    for (name, message) in refusals {
        let source = root().join(format!("tests/jvm/scala2/{name}.scala"));
        let dir = name.split('/').next().expect("a directory");
        let jar = root().join(format!("tests/jvm/scala2/{dir}/{dir}.jar"));
        let out = root().join("tmp/jvm-test/scala2").join(name);
        let scivolo = env!("CARGO_BIN_EXE_scivolo-jvm");
        let refused = output(Command::new(scivolo).arg("--cp").arg(&jar).arg("-d").arg(&out).arg(&source));
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(!refused.status.success() && stderr.contains(message), "{name}: {stderr}");
    }
}

/// The errors of the Scala 2 macros of tests/jvm/scala2/implicitmacros have dotty's positions and
/// codes, those of direct calls none.
#[test]
fn scala2_macro_errors_have_dottys_codes() {
    let errors: [(&str, &[(&str, &str)]); 4] = [
        ("missing", &[("4\t65", "E172")]),
        ("view", &[("6\t20", "E007")]),
        ("overriding", &[("4\t15", "E164")]),
        ("calls", &[("5\t12", ""), ("6\t12", ""), ("7\t12", ""), ("8\t24", ""), ("10\t19", "")]),
    ];
    let dir = root().join("tests/jvm/scala2/implicitmacros");
    let out = root().join("tmp/jvm-test/scala2-codes");
    std::fs::create_dir_all(&out).expect("a test directory");
    for (name, expected) in errors {
        let report = out.join(format!("{name}.tsv"));
        let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
        command.arg("--cp").arg(dir.join("implicitmacros.jar")).arg("--report").arg(&report);
        output(command.arg("-d").arg(out.join(name)).arg(dir.join(format!("{name}.scala"))));

        let text = std::fs::read_to_string(&report).expect("the report");
        let problems: Vec<(String, &str)> = text
            .lines()
            .filter(|l| l.starts_with("problem\terror\t"))
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .map(|f| (f[3..5].join("\t"), f[7]))
            .collect();
        let found: Vec<(&str, &str)> = problems.iter().map(|(at, code)| (at.as_str(), *code)).collect();
        assert_eq!(found, expected, "{name}: {text}");
    }
}

/// tests/jvm/javajar/enumvalues.scala against the jar: the `final val` of a Java enum's constant
/// keeps its singleton type and that of another static field of the enum is widened (dotty's
/// `isJavaEnumValue`), and the enum's class in a signature is a member of `Box`'s module class
/// (dotty's `innerType`); the `InnerClasses` entry of the enum has the flags dotty gives it, which
/// javac's `InnerClasses` entry of the enum does not carry.
#[test]
fn java_enum_values_of_a_jar_keep_their_types_and_flags() {
    let Some(jar) = shapes_jar("javajar-enumvalues") else { return };
    let out = jar.with_file_name("scala");
    run(&mut scivolo(&jar, &out, "enumvalues"));

    let bytes = std::fs::read(out.join("shapes/EnumValues.tasty")).expect("our TASTy");
    let file = tasty::Tasty::parse(&bytes).expect("a TASTy file");
    let ast = tasty::Ast::parse(file.section("ASTs").expect("trees").bytes).expect("the trees");
    let printed = tasty::dump(&ast, &file.names);
    let type_of = |name: &str| {
        let line = printed.lines().find(|l| l.trim_start().starts_with(&format!("VALDEF {name}@")));
        line.and_then(|l| l.split_once(": ")).map(|(_, t)| t.to_owned())
    };
    assert_eq!(type_of("on").as_deref(), Some("shapes.Box.Mode.ON final"), "{printed}");
    assert_eq!(type_of("All").as_deref(), Some("java.util.List[shapes.Box$.Mode] final"), "{printed}");

    let class = classfile::read(&std::fs::read(out.join("shapes/EnumValues$.class")).unwrap()).unwrap();
    let mode = class.inner_classes.iter().find(|c| c.inner == "shapes/Box$Mode").expect("Box$Mode's entry");
    let dotty_s =
        classfile::ACC_PUBLIC | classfile::ACC_STATIC | classfile::ACC_ABSTRACT | classfile::ACC_ENUM;
    assert_eq!(mode.flags, dotty_s);
}

/// Under explicit nulls, tests/jvm/javajar/wildcardresults.scala: a closure's result `b.T` for
/// `b: Box[?]` of a jar's class is avoided to the bound `<FromJavaObject>` of `Box`'s `T`, as
/// dotty types it.
#[test]
fn wildcard_parameters_of_a_jar_class_are_bounded_by_from_java_object() {
    let Some(jar) = shapes_jar("javajar-wildcards") else { return };
    let out = jar.with_file_name("scala");
    run(&mut scivolo(&jar, &out, "wildcardresults"));

    let bytes = std::fs::read(out.join("shapes/WildcardResults.tasty")).expect("our TASTy");
    let file = tasty::Tasty::parse(&bytes).expect("a TASTy file");
    let ast = tasty::Ast::parse(file.section("ASTs").expect("trees").bytes).expect("the trees");
    let printed = tasty::dump(&ast, &file.names);
    let line = printed.lines().find(|l| l.trim_start().starts_with("VALDEF got@"));
    let got = line.and_then(|l| l.split_once(": ")).map(|(_, t)| t.to_owned());
    let from_java_object = "scala.collection.immutable.List[(<special-ops>.<FromJavaObject>)?]";
    assert_eq!(got.as_deref(), Some(from_java_object), "{printed}");
}

/// Under explicit nulls, tests/jvm/javajar/nullsjar.scala types the members of
/// tests/jvm/javajar/nulls annotated `@Nonnull` or `@NotNull` non-null and those annotated
/// `@Nullable` (jsr305 or JetBrains, retained at runtime or in the class file only) `T | Null`, as
/// dotty does; nullsrefused.scala, assigning a `@Nullable` result to a `String`, is rejected.
#[test]
fn nullness_annotations_of_a_jar_type_its_members() {
    let sourcepath = root().join("tests/jvm/javajar");
    let flags = ["-sourcepath", sourcepath.to_str().expect("a UTF-8 path")];
    let Some(jar) = java_jar("javajar-nulls", "nulls/Nulls.java", &flags) else { return };
    let out = jar.with_file_name("scala");
    run(&mut scivolo(&jar, &out, "nullsjar"));

    let bytes = std::fs::read(out.join("NullsJar.tasty")).expect("our TASTy");
    let file = tasty::Tasty::parse(&bytes).expect("a TASTy file");
    let ast = tasty::Ast::parse(file.section("ASTs").expect("trees").bytes).expect("the trees");
    let printed = tasty::dump(&ast, &file.names);
    let type_of = |name: &str| {
        let line = printed.lines().find(|l| l.trim_start().starts_with(&format!("VALDEF {name}@")));
        line.and_then(|l| l.split_once(": ")).map(|(_, t)| t.to_owned())
    };
    let types = ["sure", "jetSure", "maybe", "jetMaybe", "field", "plain"].map(type_of);
    let string = Some("java.lang.String".to_owned());
    let nullable = Some("(java.lang.String | scala.Null)".to_owned());
    assert_eq!(
        types[..5],
        [string.clone(), string, nullable.clone(), nullable.clone(), nullable],
        "{printed}"
    );
    assert_eq!(types[5].as_deref(), Some("(java.lang.String)?"), "{printed}");

    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let stdout = run(Command::new("java").args(["-Xverify:all", "-cp", &classpath, "NullsJar"]));
    assert_eq!(stdout, "9\ntrue\nplain\n");

    let refused = output(&mut scivolo(&jar, &jar.with_file_name("refused"), "nullsrefused"));
    assert!(!refused.status.success(), "a `@Nullable` result was accepted as a `String`");
}

#[test]
fn inaccessible_java_classes_are_reported_and_native_classes_not_found() {
    let Some(jar) = shapes_jar("javajar-refused") else { return };
    let hidden = "constructor Hidden cannot be accessed as a member of shapes.Box.Hidden from object Hidden.";
    for (name, message) in [
        ("hidden", hidden),
        ("subpackage", "class Counter cannot be accessed as a member of shapes.type from object Subpackage."),
        ("shelf", "class Shelf cannot be accessed as a member of shapes.type from object Shelf."),
    ] {
        let out = output(&mut scivolo(&jar, &jar.with_file_name(name), name));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && stderr.contains(message), "{name}: {stderr}");
    }
    let out = output(&mut scivolo(&jar, &jar.with_file_name("native"), "native"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("value scalanative is not a member of scala"), "native: {stderr}");
}

/// tests/jvm/scala2/shapes/shapes.scala compiles as dotty does: the `InnerClasses` entry of the
/// class of a nested object of a Scala 2 pickle is public static, not final; the synthetic
/// `apply` of a Scala 2 case class takes its default from `$lessinit$greater$default$2`; the TASTy
/// names the default getters of a Scala 2 pickle as default getters (`greet[DefaultGetter 0]`).
#[test]
fn scala2_class_files_are_used_as_dotty_uses_them() {
    let source = root().join("tests/jvm/scala2/shapes/shapes.scala");
    let jar = root().join("tests/jvm/scala2/shapes/shapes.jar");
    let out = root().join("tmp/jvm-test/scala2-inner");
    let _ = std::fs::remove_dir_all(&out);
    run(Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .arg("--cp")
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(&source));
    let bytes = std::fs::read(out.join("Shapes$.class")).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("$lessinit$greater$default$2") && !text.contains("apply$default$2"));
    let class = classfile::read(&bytes).unwrap();
    let nested = class.inner_classes.iter().find(|c| c.inner == "shapes/Tools$Nested$").expect("an entry");
    assert_eq!(nested.flags, classfile::ACC_PUBLIC | classfile::ACC_STATIC);

    let tasty = std::fs::read(out.join("Shapes.tasty")).unwrap();
    let simple = |name: &str| tasty.windows(name.len()).any(|w| w == name.as_bytes());
    assert!(simple("greet") && !simple("greet$default$1") && !simple("<init>$default$2"));
}

/// tests/jvm/scala2/supers/supers.scala implements the super accessors of the traits of a Scala 2
/// pickle `ACC_PUBLIC` only and those of its own trait `Shifting` also `ACC_SYNTHETIC`, as dotty.
#[test]
fn super_accessors_of_scala2_traits_are_not_synthetic() {
    let source = root().join("tests/jvm/scala2/supers/supers.scala");
    let jar = root().join("tests/jvm/scala2/supers/supers.jar");
    let out = root().join("tmp/jvm-test/scala2-supers");
    let _ = std::fs::remove_dir_all(&out);
    run(Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .arg("--cp")
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(&source));
    let mut accessors = Vec::new();
    for name in ["Both", "Stacked", "ShiftedLast", "DoubledLast"] {
        let class = classfile::read(&std::fs::read(out.join(format!("{name}.class"))).unwrap()).unwrap();
        let supers = class.methods.into_iter().filter(|m| m.name.contains("$$super$"));
        accessors.extend(supers.map(|m| format!("{name}.{} {:#06x}", m.name, m.access)));
    }
    let dotty_s = [
        "Both.supers$Twice$$super$f 0x0001",
        "Both.supers$Twice$$super$g 0x0001",
        "Stacked.supers$Doubling$$super$push 0x0001",
        "ShiftedLast.supers$Doubling$$super$push 0x0001",
        "ShiftedLast.Shifting$$super$push 0x1001",
        "DoubledLast.Shifting$$super$push 0x1001",
        "DoubledLast.supers$Doubling$$super$push 0x0001",
    ];
    assert_eq!(accessors, dotty_s);
}

/// tests/jvm/scala2/extractors/extractors.scala matches a Scala 2 case class with a repeated
/// parameter as dotty does: through its case accessors when the pattern has one argument per
/// accessor (`Prefixed(p, xs*)`), through `unapplySeq` otherwise (`Many(a, rest*)`).
#[test]
fn scala2_case_classes_are_matched_by_accessors_as_in_dotty() {
    let source = root().join("tests/jvm/scala2/extractors/extractors.scala");
    let jar = root().join("tests/jvm/scala2/extractors/extractors.jar");
    let out = root().join("tmp/jvm-test/scala2-accessors");
    let _ = std::fs::remove_dir_all(&out);
    run(Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .arg("--cp")
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(&source));
    let bytes = std::fs::read(out.join("Extractors$.class")).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("(Lextractors/Many;)Lscala/Option;"));
    assert!(!text.contains("(Lextractors/Prefixed;)Lscala/Option;"));
}

/// tests/jvm/scala2/arrays/inter.scala passes an `Array[B & A]` to a Scala 2 method erased as
/// `B[]` and fails with dotty's `ClassCastException`, as upstream entry 92 states (#1099);
/// skipped without java.
#[test]
fn an_array_of_an_intersection_into_a_scala2_method_fails_as_in_dotty() {
    if Command::new("java").arg("--version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let source = root().join("tests/jvm/scala2/arrays/inter.scala");
    let jar = root().join("tests/jvm/scala2/arrays/arrays.jar");
    let out = root().join("tmp/jvm-test/scala2-inter");
    let _ = std::fs::remove_dir_all(&out);
    run(Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .arg("--cp")
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(&source));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), jar.display(), library.display());
    let ran = output(Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Inter"]));
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(!ran.status.success());
    assert!(
        stderr.contains("ClassCastException: class [Larrays.A; cannot be cast to class [Larrays.B;"),
        "{stderr}"
    );
}
