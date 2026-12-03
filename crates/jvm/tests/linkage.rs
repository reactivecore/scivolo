//! Members and references of class files as dotty writes them, read through `javap`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Scala Native's library, whose classes the JVM has only when it is on the class path.
const NATIVELIB: &str = "ref/libs/nativelib_native0.5_3-0.5.13.jar";

/// Runs scivolo-jvm on tests/jvm/linkage/`name`.scala with `args` into a directory of its own for
/// each number of `args`; the output directory and run.
fn scivolo(name: &str, args: &[&Path]) -> (PathBuf, Output) {
    let out = root().join("tmp/jvm-test").join(format!("linkage-{name}-{}", args.len()));
    let _ = std::fs::remove_dir_all(&out);
    let source = root().join("tests/jvm/linkage").join(format!("{name}.scala"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    for &cp in args {
        command.arg("--cp").arg(cp);
    }
    let run = command.arg("-d").arg(&out).arg(source).output().expect("running scivolo-jvm");
    (out, run)
}

/// Compiles tests/jvm/linkage/`name`.scala into tmp/jvm-test/linkage-`name`, seeing jars `cp`.
fn compile_with(name: &str, cp: &[&Path]) -> PathBuf {
    let (out, run) = scivolo(name, cp);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    out
}

fn compile(name: &str) -> PathBuf {
    compile_with(name, &[])
}

/// The `javap -c -p` text of `class` under `out`; none without a `javap` on the PATH.
fn javap(out: &Path, class: &str) -> Option<String> {
    let run = Command::new("javap").args(["-c", "-p", "-cp"]).arg(out).arg(class).output().ok()?;
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// Static forwarders of JDK default methods see the object's type arguments; the outer reference
/// of a class nested in an inner class of a generic class names the generic outer class; a class
/// in a method of a local class names that method's type parameter.
#[test]
fn generic_signatures_of_forwarders_and_outer_references() {
    let out = compile("generics");
    let Some(local) = javap(&out, "generics.Blocks$$anon$2") else { return };
    assert!(local.contains("implements generics.Marker, scala.Function0<T>"), "{local}");
    let Some(forwarders) = javap(&out, "generics.ByLength") else { return };
    let expected = "public static java.util.Comparator<java.lang.String> reversed()";
    assert!(forwarders.contains(expected), "{forwarders}");
    let Some(selfish) = javap(&out, "generics.Selfish$Inner") else { return };
    assert!(selfish.contains("final generics.Selfish $outer;"), "{selfish}");
    let Some(nested) = javap(&out, "generics.Outer$Mid$In") else { return };
    for expected in
        ["final generics.Outer<TA>.Mid $outer;", "generics.Outer<TA>.Mid generics$Outer$Mid$In$$$outer()"]
    {
        assert!(nested.contains(expected), "{expected} in\n{nested}");
    }
}

/// An intersection of nested classes erases to the subclass, whatever their names; static
/// forwarders come in the order of the methods' source names.
#[test]
fn intersections_of_nested_classes_erase_to_the_subclass() {
    let out = compile("glb");
    let Some(text) = javap(&out, "glb.Nest") else { return };
    assert!(text.contains("public static int glb(glb.Nest$Z)"), "{text}");
    let Some(names) = javap(&out, "glb.FullNames$") else { return };
    for expected in ["named(glb.Ab, glb.Ab$c)", "swapped(glb.Ab, glb.Ab$c)", "values(int)"] {
        assert!(names.contains(expected), "{expected} in\n{names}");
    }
    let Some(mirror) = javap(&out, "glb.Operators") else { return };
    let at = |name: &str| mirror.find(&format!("int {name}(int)")).expect(name);
    assert!(at("$plus") < at("$less") && at("$less") < at("a"), "{mirror}");
}

/// Hoisted superclass constructor arguments take the type parameters of the class and run.
#[test]
fn hoisted_super_arguments_are_polymorphic() {
    let out = compile("superargs");
    let Some(text) = javap(&out, "superargs.Top") else { return };
    let expected = "private static <A> scala.Function0<A> Top$superArg$1(A)";
    assert!(text.contains(expected), "{expected} in\n{text}");
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "superargs.Main"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "first\n(1,c)\nd\n");
}

/// `self.type` and `this.type` of a trait with a self type erase to the self type's class, also in
/// generic signatures and as a cast's target; the code verifies and runs.
#[test]
fn this_types_of_traits_with_self_types_erase_to_the_self_type() {
    let out = compile("selferasure");
    let Some(text) = javap(&out, "selferasure.WithEndMarker") else { return };
    for expected in
        ["selferasure.Tree dropEndMarker()", "selferasure.Tree asThis()", "selferasure.Tree twice()"]
    {
        assert!(text.contains(expected), "{expected} in\n{text}");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "selferasure.Main"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "true\ntrue\nList(a)\ntrue\n");
}

/// A `Null$` call in a branch of a join of type `Null` jumps without being replaced by `null`;
/// the value is adapted after the join, and the code verifies and runs.
#[test]
fn null_values_are_adapted_after_their_joins() {
    let out = compile("nulljoin");
    let Some(text) = javap(&out, "nulljoin.Main$") else { return };
    let lines: Vec<&str> = text.lines().collect();
    let call = "Method none:()Lscala/runtime/Null$;";
    let jumps = lines.windows(2).filter(|w| w[0].contains(call) && w[1].contains("goto")).count();
    assert_eq!(jumps, 2, "{text}");
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "nulljoin.Main"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "null\nnull\nnull\nread\n");
}

/// The `javap -v -p -l` text of `class` under `out`; none without a `javap` on the PATH.
fn javap_verbose(out: &Path, class: &str) -> Option<String> {
    let run = Command::new("javap").args(["-v", "-p", "-l", "-cp"]).arg(out).arg(class).output().ok()?;
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// The line marks and the `Deprecated` attribute of the member of `javap_verbose` text `text`
/// declared by `header`.
fn member_lines<'a>(text: &'a str, header: &str) -> Vec<&'a str> {
    let start = text.find(header).unwrap_or_else(|| panic!("{header} in\n{text}"));
    let member = &text[start..];
    let member = &member[..member.find("\n\n").unwrap_or(member.len())];
    member.lines().map(str::trim).filter(|l| l.starts_with("line ") || l.starts_with("Deprecated")).collect()
}

/// Line marks and `Deprecated` as dotty writes them: a value class extension method's object of
/// the receiver's line, an array update after its operands, a field initializer's `this` of its
/// value's line, no line for the `()` ending a secondary constructor, a branch's match marked again
/// on its scrutinee's line after the cases' line, a lazy value's `VarHandle` set on the line its
/// class's parents end, an `InnerClasses` entry for an object with an operator name, and the
/// conversion of an implicit class deprecated for companion methods, the class only if for
/// companion classes.
#[test]
fn line_marks_and_deprecations_follow_dotty() {
    let out = compile("lines");
    let Some(calls) = javap_verbose(&out, "lines.Calls$") else { return };
    let extension = member_lines(&calls, "java.lang.String[] extension(");
    assert_eq!(extension, ["line 5: 0", "line 5: 6", "line 6: 22", "line 7: 30"], "{calls}");
    assert_eq!(member_lines(&calls, "void update(").last(), Some(&"line 12: 42"), "{calls}");
    for conversion in ["A Wrapped(A)", "A Both(A)"] {
        assert!(member_lines(&calls, conversion).contains(&"Deprecated: true"), "{calls}");
    }
    let Some(fields) = javap_verbose(&out, "lines.Fields") else { return };
    let primary = member_lines(&fields, "public lines.Fields(int, int)");
    assert_eq!(primary, ["line 25: 0", "line 27: 4", "line 26: 12"], "{fields}");
    assert_eq!(member_lines(&fields, "public lines.Fields(int);"), ["line 31: 0", "line 32: 2"], "{fields}");
    let Some(branches) = javap_verbose(&out, "lines.Branches$") else { return };
    let contracted = member_lines(&branches, "java.lang.Object contracted(");
    assert_eq!(
        contracted,
        ["line 36: 0", "line 36: 11", "line 37: 15", "line 38: 31", "line 39: 33"],
        "{branches}"
    );
    let Some(handles) = javap_verbose(&out, "lines.Handles") else { return };
    assert_eq!(member_lines(&handles, "static {}"), ["line 43: 0"], "{handles}");
    let Some(operators) = javap_verbose(&out, "lines.Operators$") else { return };
    assert!(operators.contains("// $colon$plus$=class scala/collection/package$$colon$plus$"), "{operators}");
    for (class, deprecated) in [("lines.Calls$Wrapped", false), ("lines.Calls$Both", true)] {
        let Some(text) = javap_verbose(&out, class) else { return };
        assert_eq!(text.lines().any(|l| l == "Deprecated: true"), deprecated, "{text}");
    }
}

/// A super call's `this` is marked on the line of `super`, as dotty does, also when the call
/// spans several lines.
#[test]
fn super_receivers_are_on_the_line_of_super() {
    let out = compile("curriedsuperlines");
    let Some(text) = javap_verbose(&out, "CslSub") else { return };
    assert_eq!(
        member_lines(&text, "public int t(int, int)"),
        ["line 7: 0", "line 8: 1", "line 9: 4"],
        "{text}"
    );
}

/// The object of a private class whose default getter the class calls is public under its
/// expanded name, as dotty's `ExpandPrivate` makes it.
#[test]
fn objects_of_private_classes_called_from_the_class_are_expanded() {
    let out = compile("privdefaultcompanion");
    let Some(text) = javap(&out, "privdefaultcompanion$") else { return };
    let field = "public static final privdefaultcompanion$Impl$ privdefaultcompanion$$$Impl;";
    assert!(text.lines().any(|l| l.trim() == field), "{text}");
}

/// The opcodes of the member of `javap` text `text` declared by `header`.
fn member_ops<'a>(text: &'a str, header: &str) -> Vec<&'a str> {
    let start = text.find(header).unwrap_or_else(|| panic!("{header} in\n{text}"));
    let member = &text[start..];
    let member = &member[..member.find("\n\n").unwrap_or(member.len())];
    let ops =
        member.lines().filter_map(|l| l.trim().split_once(": ").filter(|(at, _)| at.parse::<u32>().is_ok()));
    ops.filter_map(|(_, op)| op.split_whitespace().next()).collect()
}

/// Whether `ops` has the run `run`.
fn has_run(ops: &[&str], run: &[&str]) -> bool {
    ops.windows(run.len()).any(|w| w == run)
}

/// A lambda's result inferred from alternatives with a universal trait in common is that trait,
/// `Matchable` dropped as a transparent trait, as dotty infers it.
#[test]
fn lambdas_returning_universal_traits_return_the_trait() {
    let out = compile("universallambda");
    let Some(text) = javap(&out, "universallambda$") else { return };
    assert!(text.contains("private static final UlResult at$$anonfun$2(int);"), "{text}");
}

/// A cast a type pattern and an extractor pattern of later cases share is one local, as dotty's
/// `mergeTests` merges bindings of casts to the same type however its prefix is written.
#[test]
fn casts_of_merged_type_tests_are_shared() {
    let out = compile("tuplecasts");
    let Some(text) = javap(&out, "tuplecasts$") else { return };
    let merge = &text[text.find(" merge(TcRes").unwrap_or_else(|| panic!("{text}"))..];
    let merge = &merge[..merge.find("\n\n").unwrap_or(merge.len())];
    let casts = merge.lines().filter(|l| l.contains("checkcast") && l.ends_with("// class TcErr")).count();
    assert_eq!(casts, 3, "{merge}");
}

/// Type tests of later cases to the same type written apart are one test, as dotty's
/// `TypeTest` equality by `=:=`.
#[test]
fn type_tests_of_the_same_type_are_shared() {
    let out = compile("tuplecasts");
    let Some(text) = javap(&out, "tuplecasts$") else { return };
    let inter = &text[text.find(" inter(scala").unwrap_or_else(|| panic!("{text}"))..];
    let inter = &inter[..inter.find("\n\n").unwrap_or(inter.len())];
    let tests =
        inter.lines().filter(|l| l.contains("instanceof") && l.ends_with("// class scala/Product")).count();
    assert_eq!(tests, 1, "{inter}");
}

/// As dotty compiling the library with the source: the forwarder of a bridge overriding a library
/// class's bridge, without a signature; a library class's bridge not forwarded where a member it
/// overrides is, mixed in or not; the `@throws` of a library method a bridge overrides.
#[test]
fn forwarders_see_the_bridges_and_mixin_forwarders_of_the_library() {
    let out = root().join("tmp/jvm-test/linkage-libforwarders");
    let _ = std::fs::remove_dir_all(&out);
    let source = root().join("tests/jvm/linkage/libforwarders.scala");
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.args(["--scalalib", "--cp"]).arg(libs::scala_library().expect("Scala's library"));
    let run = command.arg("-d").arg(&out).arg(source).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let Some(text) = javap_verbose(&out, "libforwarders.Nl") else { return };
    let flags = |header: &str| {
        let start = text.find(header).unwrap_or_else(|| panic!("{header} in\n{text}"));
        let flags = text[start..].lines().find(|l| l.trim().starts_with("flags:")).unwrap_or_default();
        flags.contains("ACC_SYNTHETIC")
    };
    assert!(flags("public static boolean isDefinedAt(java.lang.Object);"), "{text}");
    assert!(text.contains("public static scala.collection.IterableFactory iterableFactory();"), "{text}");
    assert!(text.contains("public static scala.collection.View<scala.runtime.Nothing$> view();"), "{text}");
    let and_then = "scala.Function1<java.lang.Object, A> andThen(";
    assert!(!flags(and_then), "{text}");
    let thrown = "public static java.lang.Object apply(int) throws java.lang.IndexOutOfBoundsException;";
    assert!(text.contains(thrown), "{text}");
}

/// As dotty's member lookup: a concrete member of a superclass forwarded over a deferred one of a
/// trait mixed in later; a trait member reached by a path past a class's bridge forwarded over
/// that bridge, so the forwarder is not synthetic.
#[test]
fn forwarders_take_the_member_dotty_selects() {
    let out = compile("forwardermerge");
    let Some(m) = javap_verbose(&out, "forwardermerge.M") else { return };
    assert!(m.contains("public static int m();"), "{m}");
    let Some(w) = javap_verbose(&out, "forwardermerge.W") else { return };
    let start = w.find("public static java.lang.Object view();").unwrap_or_else(|| panic!("{w}"));
    let flags = w[start..].lines().find(|l| l.trim().starts_with("flags:")).unwrap_or_default();
    assert!(!flags.contains("ACC_SYNTHETIC"), "{w}");
}

/// As dotty: the `this` qualifier of an enum case kept as a statement, a `Null$` or `Nothing$`
/// cast returned as it is, and, in a method with a protected range, a dead block after each store.
#[test]
fn phantom_values_and_static_qualifiers_follow_dotty() {
    let out = compile("phantoms");
    let Some(color) = javap(&out, "phantoms.Color$") else { return };
    let value_of = member_ops(&color, "phantoms.Color valueOf(");
    assert!(has_run(&value_of, &["aload_0", "pop", "getstatic", "areturn"]), "{color}");
    let init = member_ops(&color, "static {}");
    assert!(has_run(&init, &["iconst_0", "getstatic", "pop", "getstatic", "aastore"]), "{color}");
    let Some(prim) = javap(&out, "phantoms.Prim") else { return };
    let nul = member_ops(&prim, "scala.runtime.Null$ nul()");
    assert!(!nul.contains(&"pop") && has_run(&nul, &["checkcast", "areturn"]), "{prim}");
    let nothing = member_ops(&prim, "scala.runtime.Nothing$ nothing()");
    assert!(!nothing.contains(&"athrow") && has_run(&nothing, &["checkcast", "areturn"]), "{prim}");
    let init = member_ops(&prim, "java.lang.Object nothing$lzyINIT1()");
    assert!(has_run(&init, &["athrow", "athrow", "nop"]), "{prim}");
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "phantoms.Main"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "Red\nList(Red, Green)\nnull\nno value\n");
}

/// The static forwarder of a synthetic trait method, the body of a lambda an anonymous class
/// calls, is public and static only, as dotty's `makeStatifiedDefSymbol` makes it.
#[test]
fn trait_forwarders_of_synthetic_methods_are_not_synthetic() {
    let out = compile("forwarderflags");
    let Some(text) = javap_verbose(&out, "forwarderflags.Ord") else { return };
    let forwarder = "forwarderflags$Ord$$_$orElse$$anonfun$1$(";
    let start = text.find(forwarder).unwrap_or_else(|| panic!("{forwarder} in\n{text}"));
    let flags = text[start..].lines().find(|l| l.trim().starts_with("flags:"));
    assert_eq!(flags.map(str::trim), Some("flags: (0x0009) ACC_PUBLIC, ACC_STATIC"), "{text}");
}

/// A call of a generic value class's method on a receiver evaluated once casts its result once;
/// `new` of a Scala 2 class is not pure (dotty sets `NoInits` on Scala 2 traits only), so its
/// receiver is evaluated once too.
#[test]
fn generic_value_class_calls_on_receivers_evaluated_once() {
    let out = compile_with("vcevalonce", &[&root().join("tests/jvm/scala2/valueclasses/valueclasses.jar")]);
    let Some(text) = javap(&out, "VcEvalOnce$") else { return };
    let method = |name: &str| {
        let start = text.find(&format!(" {name}();")).unwrap_or_else(|| panic!("{name} in\n{text}"));
        let end = text[start..].find("\n\n").map_or(text.len(), |e| start + e);
        text[start..end].to_owned()
    };
    let mapped = method("mapped");
    assert_eq!(mapped.matches("checkcast").count(), 1, "{mapped}");
    let scala2 = method("scala2");
    let stored = scala2.find("astore").unwrap_or_else(|| panic!("a stored receiver in\n{scala2}"));
    assert!(stored < scala2.find("valueclasses/Box$.MODULE$").expect("the extension's object"), "{scala2}");
}

/// An inherited Java field named without a qualifier is accessed in the class of its `this`, as
/// dotty's `fieldOp` with the qualifier's class.
#[test]
fn inherited_java_fields_are_accessed_in_the_class_of_this() {
    let out = compile("inheritedfields");
    let Some(text) = javap(&out, "inheritedfields.Interrupted$") else { return };
    for op in [": putfield", ": getfield"] {
        let access = text.lines().find(|l| l.contains(op)).unwrap_or_else(|| panic!("{op} in\n{text}"));
        assert!(access.ends_with("// Field bytesTransferred:I"), "{access}");
    }
}

/// The protected accessors of an object call the members they access in the object's class, as
/// dotty's `AccessProxies` on the object's `this`.
#[test]
fn protected_accessors_of_objects_call_in_the_object_class() {
    let out = compile("protectedobjects");
    let Some(text) = javap(&out, "protectedobjects.b.O$") else { return };
    for member in ["bump:(I)I", "count_$eq:(I)V"] {
        let call = text.lines().find(|l| l.contains(member)).unwrap_or_else(|| panic!("{member} in\n{text}"));
        assert!(call.ends_with(&format!("// Method {member}")), "{call}");
    }
}

#[test]
fn lambdas_defining_local_methods_of_static_methods_stay_static() {
    let out = compile("staticlambdas");
    let Some(text) = javap(&out, "Staticunused") else { return };
    assert!(!text.contains("Staticunused$.MODULE$"), "{text}");
    let Some(object) = javap(&out, "Staticunused$") else { return };
    assert!(object.contains("public static final int Staticunused$$_$_$$anonfun$1(int);"), "{object}");
}

/// A method of a given that `summonInline` finds is called on the given's class, through the
/// bridge of the method it selects; a class in a local given's right-hand side is enclosed by the
/// given's accessor. The code verifies and runs.
#[test]
fn summoned_givens_are_receivers_and_local_givens_enclose_their_classes() {
    let out = compile("givencalls");
    let Some(main) = javap(&out, "givencalls.Main$") else { return };
    let expected = "invokevirtual // Method givencalls/Show$given_Show_Int$.show:(Ljava/lang/Object;)";
    assert!(plain(&main).contains(expected), "{expected} in\n{main}");
    let Some(anon) = javap_verbose(&out, "givencalls.Main$$anon$1") else { return };
    assert!(anon.contains("// givencalls.Main$.loc$1"), "{anon}");
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "givencalls.Main"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "int 3 long 1\n");
}

/// The `EnclosingMethod` of a class in a super call argument names the constructor, of one in an
/// `apply` specialized for primitives or in a class body's by-name argument none. It runs.
#[test]
fn enclosing_methods_are_dotty_original_owners() {
    let out = compile("enclosing");
    for (class, expected) in [
        ("Sub$$anon$1", "// enclosing.Sub.<init>"),
        ("Captured$Local$1", "// enclosing.Captured"),
        ("Spec$Days$2$", "// enclosing.Spec"),
    ] {
        let Some(text) = javap_verbose(&out, &format!("enclosing.{class}")) else { return };
        let line = text.lines().find(|l| l.starts_with("EnclosingMethod")).unwrap_or_default();
        assert!(line.ends_with(expected), "{expected} in\n{text}");
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "enclosing.Main"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "mon\n6 3\n");
}

/// `javap` text `text` with constant pool indexes and code offsets dropped and blanks collapsed.
fn plain(text: &str) -> String {
    let offset = |w: &str| w.strip_suffix(':').is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
    text.split_whitespace().filter(|w| !w.starts_with('#') && !offset(w)).collect::<Vec<_>>().join(" ")
}

/// Code as dotty generates it: the enclosing instance of a static object passed to a parent
/// constructor as the object, a `Null`-typed receiver, cast operand and concatenated `Nothing`
/// value loaded at their own types, a `Null`-typed field passed as `null`, no line in the setter
/// of a `Unit` field, and the iterator of a long tuple's tail taken through `Product`. The code
/// verifies and runs.
#[test]
fn code_shapes_follow_dotty() {
    let out = compile("codeshapes");
    let Some(anon) = javap(&out, "codeshapes.Holder$$anon$1") else { return };
    let expected = "getstatic // Field codeshapes/Holder$.MODULE$:Lcodeshapes/Holder$; invokespecial";
    assert!(plain(&anon).contains(expected), "{anon}");
    let Some(main) = javap(&out, "codeshapes.Main$") else { return };
    let main = plain(&main);
    for expected in [
        "aload_1 invokevirtual // Method java/lang/Object.toString",
        "$qmark$qmark$qmark:()Lscala/runtime/Nothing$; invokedynamic 0 // InvokeDynamic areturn",
        "invokeinterface 1 // InterfaceMethod scala/Product.productIterator",
        "checkcast // class scala/Tuple6",
        "n0:()Lscala/runtime/Null$; checkcast // class \"[I\"",
    ] {
        assert!(main.contains(expected), "{expected} in\n{main}");
    }
    let Some(chan) = javap(&out, "codeshapes.Chan") else { return };
    let expected = "nul:Lscala/runtime/Null$; pop aconst_null invokevirtual";
    assert!(plain(&chan).contains(expected), "{chan}");
    let Some(fields) = javap_verbose(&out, "codeshapes.Fields") else { return };
    assert!(member_lines(&fields, "public void unit_$eq(").is_empty(), "{fields}");
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "codeshapes.Main"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "null\ntrue\n4 npe (2,3,4,5,6,7)\n");
}

/// Without Scala Native's library on the class path its API does not exist, as for dotty.
#[test]
fn scala_native_api_without_its_jar_is_not_found() {
    let (_, run) = scivolo("rawtypes", &[]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("value scalanative is not a member of scala"), "{stderr}");
}

/// An inline method of Scala Native's API is not found either, which leaves no reference to it.
#[test]
fn scala_native_inline_api_without_its_jar_is_not_found() {
    let (_, run) = scivolo("nativesizeof", &[]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("value scalanative is not a member of scala"), "{stderr}");
}

/// The names imported from Scala Native's API without its jar are errors that report nothing more,
/// in types and applied, as dotty's two E008 errors of tests/jvm/linkage/nativeimports.scala.
#[test]
fn names_imported_from_the_missing_scala_native_api_report_nothing_more() {
    let (_, run) = scivolo("nativeimports", &[]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    let error = "value scalanative is not a member of scala";
    assert!(!run.status.success());
    assert!(stderr.starts_with("type errors: ") && stderr.matches(error).count() == 2, "{stderr}");
    assert!(stderr.contains(&format!(":1:13: {error}")) && stderr.contains(&format!(":2:13: {error}")));
}

/// A wildcard import of the missing Scala Native API supplies every name as an error, in
/// annotations, singleton types, patterns, context bounds and extension calls, so only its first
/// error is reported, as dotty's one E008 of tests/jvm/linkage/nativewildcards.scala.
#[test]
fn wildcard_imports_from_the_missing_scala_native_api_supply_every_name() {
    let (_, run) = scivolo("nativewildcards", &[]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success());
    assert_eq!(stderr.matches("is not a member").count(), 1, "{stderr}");
    assert!(
        stderr.contains("nativewildcards.scala:1:13: value scalanative is not a member of scala"),
        "{stderr}"
    );
}

/// A `given` import of the missing Scala Native API supplies no names, so a later unresolved name
/// is reported, as dotty's E006 at 4:15 of tests/jvm/linkage/nativegivens.scala.
#[test]
fn given_imports_from_the_missing_scala_native_api_supply_no_names() {
    let (_, run) = scivolo("nativegivens", &[]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success());
    assert!(stderr.contains("nativegivens.scala:4:15"), "{stderr}");
}

/// A named argument of a constant type, `a = { 1 + 1 }`, stays in place when the arguments are
/// lifted, as dotty's `LiftComplex`: `main` stores no `Int` local.
#[test]
fn named_constant_arguments_are_not_lifted() {
    let out = compile("liftedconstants");
    let Some(main) = javap(&out, "liftedconstants$") else { return };
    let main = plain(&main);
    assert!(main.contains("invokevirtual // Method describe:(I)Ljava/lang/String; astore_3"), "{main}");
    assert!(!main.contains("istore"), "{main}");
}

/// The methods lifted into a class, also from local classes, follow dotty's order: those of the
/// constructor's statements first, then those of the methods, each in the order of the statements.
#[test]
fn lifted_methods_of_local_classes_follow_their_statements() {
    let out = compile("liftorder");
    let Some(text) = javap(&out, "D") else { return };
    let lifted: Vec<&str> = text
        .lines()
        .filter(|l| l.contains(" static final int ") && l.ends_with("(int);"))
        .filter_map(|l| Some(l.rsplit(['_', ' ']).next()?.trim_start_matches('$')))
        .collect();
    let expected =
        ["sc$1(int);", "de$1(int);", "vw$1(int);", "mb$1(int);", "ma$1(int);", "own$1(int);", "lf$1(int);"];
    assert_eq!(lifted, expected, "{text}");
}

/// The methods lifted from lambdas of anonymous classes in a method sit among the method's own
/// lambdas in dotty's order: in traversal order, a lambda after the classes in it.
#[test]
fn lifted_methods_of_anonymous_classes_follow_their_place() {
    let out = compile("anonlambdaorder");
    let Some(text) = javap(&out, "AnonLambdaOrder") else { return };
    let lifted: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("anonfun$") && l.ends_with(");"))
        .filter_map(|l| l.split('(').next()?.rsplit(' ').next())
        .collect();
    let expected = [
        "c$$anonfun$1",
        "AnonLambdaOrder$$anon$1$$_$$lessinit$greater$$anonfun$1",
        "AnonLambdaOrder$$anon$2$$_$$lessinit$greater$$anonfun$2",
        "c$$anonfun$2",
        "AnonLambdaOrder$$anon$3$$_$$lessinit$greater$$anonfun$3",
        "c$$anonfun$3",
        "c$$anonfun$adapted$1",
    ];
    assert_eq!(lifted, expected, "{text}");
}

/// The methods lifted from an anonymous class in a lambda of another's constructor come before
/// those of a later anonymous class of the same method, as in dotty's traversal.
#[test]
fn lifted_methods_of_nested_anonymous_classes_follow_their_place() {
    let out = compile("nestedanonorder");
    let Some(text) = javap(&out, "NestedAnonOrder") else { return };
    let lifted: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("anonfun$") && l.ends_with(");"))
        .filter_map(|l| l.split('(').next()?.rsplit(' ').next())
        .collect();
    let expected = [
        "NestedAnonOrder$$anon$2$$_$$lessinit$greater$$anonfun$2",
        "NestedAnonOrder$$anon$3$$_$$lessinit$greater$$anonfun$3",
    ];
    assert_eq!(lifted, expected, "{text}");
}

/// A match on Java's `byte` constants is a switch, as dotty's.
#[test]
fn matches_on_java_byte_constants_are_switches() {
    let out = compile("switches");
    let Some(text) = javap(&out, "switches.JavaConstants$") else { return };
    assert!(text.contains("tableswitch   { // 4 to 9") && text.contains("lookupswitch  { // 5"), "{text}");
    assert!(!text.contains("if_icmp"), "{text}");
}

/// `Array.ofDim` of several dimensions is a `multianewarray`, of one an `anewarray`, as dotty's.
#[test]
fn array_of_dims_is_a_new_array_instruction() {
    let out = compile("ofdim");
    let Some(text) = javap(&out, "ofdim.Matrices$") else { return };
    for expected in [", 2 // class \"[[J\"", ", 3 // class \"[[[Ljava/lang/String;\"", "anewarray"] {
        let squeezed = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(squeezed.contains(expected), "{expected} in\n{text}");
    }
    assert!(!text.contains("scala/runtime/Arrays"), "{text}");
}

/// A tuple of opaque aliases of `Long` outside their scope is a specialized tuple, as dotty's.
#[test]
fn tuples_of_opaque_longs_are_specialized() {
    let out = compile("opaquetuples");
    let Some(text) = javap(&out, "opaquetuples.Flags$") else { return };
    for expected in ["scala/Tuple2$mcJJ$sp.\"<init>\":(JJ)V", "scala/Tuple2._1$mcJ$sp:()J"] {
        assert!(text.contains(expected), "{expected} in\n{text}");
    }
}

/// A lambda in the constructor of an anonymous class becomes a method of the top-level class:
/// static, else an instance method where it calls a local method needing `this`; it takes the
/// values it uses before those of the local methods it calls.
#[test]
fn constructor_lambdas_of_anonymous_classes_lift_into_the_top_level_class() {
    let out = compile("ctorlambdas");
    let Some(m) = javap(&out, "ctorlambdas.M") else { return };
    let expected = "public static final void \
        ctorlambdas$M$$anon$1$$_$$lessinit$greater$$anonfun$1(ctorlambdas.M, int, int);";
    assert!(m.contains(expected), "{expected} in\n{m}");
    let Some(matches) = javap(&out, "ctorlambdas.MatchType") else { return };
    for expected in [
        "private scala.collection.immutable.List<java.lang.Object> ctx;",
        "private final int info$1(int, int);",
        "public final void \
         ctorlambdas$MatchType$$anon$2$$_$$lessinit$greater$$anonfun$2(ctorlambdas.MatchType, int, int);",
    ] {
        assert!(matches.contains(expected), "{expected} in\n{matches}");
    }
    let Some(anon) = javap(&out, "ctorlambdas.MatchType$$anon$2") else { return };
    assert!(!anon.contains("anonfun"), "{anon}");
    let Some(object) = javap(&out, "ctorlambdas.O$") else { return };
    let expected = "public final void ctorlambdas$O$$anon$3$$_$$lessinit$greater$$anonfun$3(int, int);";
    assert!(object.contains(expected), "{expected} in\n{object}");
    let Some(generic) = javap(&out, "ctorlambdas.Gen") else { return };
    let expected = "public static void ctorlambdas$Gen$$anon$4$$_$$lessinit$greater$$anonfun$5(\
        scala.Function1, scala.runtime.ObjectRef, ctorlambdas.Gen, int);";
    assert!(generic.contains(expected), "{expected} in\n{generic}");
}

/// A lambda in a constructor's default argument is named after the getter's dotty spelling; those
/// of a class in another's constructor are numbered with that constructor's, in the order of the
/// trees.
#[test]
fn lifted_lambdas_have_dotty_names() {
    let out = compile("liftnames");
    let Some(getters) = javap(&out, "liftnames.LogVisitor$") else { return };
    let expected = "private static final void $lessinit$greater$default$2$$anonfun$1(java.lang.String);";
    assert!(getters.contains(expected), "{expected} in\n{getters}");
    let Some(a) = javap(&out, "liftnames.A") else { return };
    for expected in [
        "public static final void liftnames$A$$anon$1$$_$$lessinit$greater$$anonfun$1(liftnames.A, int);",
        "private static final void $init$$$anonfun$2(int, int);",
    ] {
        assert!(a.contains(expected), "{expected} in\n{a}");
    }
    let Some(h) = javap(&out, "liftnames.H") else { return };
    for expected in [
        "liftnames$H$$anon$3$$_$$lessinit$greater$$anonfun$3(scala.runtime.IntRef, int, int);",
        "liftnames$H$$anon$2$$_$$lessinit$greater$$anonfun$4(scala.runtime.IntRef, int, int);",
    ] {
        assert!(h.contains(expected), "{expected} in\n{h}");
    }
}

#[test]
fn raw_pointers_are_ordinary_classes() {
    let out = compile_with("rawtypes", &[&root().join(NATIVELIB)]);
    let Some(text) = javap(&out, "RawTypes$") else { return };
    for expected in [
        "public boolean isNull(scala.scalanative.runtime.RawPtr)",
        "public boolean sameSize(scala.scalanative.runtime.RawSize, scala.scalanative.runtime.RawSize)",
        "public java.lang.Object kept(scala.scalanative.runtime.RawPtr)",
        "public scala.scalanative.runtime.RawPtr[] held(scala.scalanative.runtime.RawPtr)",
        "ifnonnull",
    ] {
        assert!(text.contains(expected), "{expected} in\n{text}");
    }
}

/// A class's own outer accessor comes before those of the traits it mixes in, which come in
/// dotty's `mixins` order (the linearization reversed), as `ExplicitOuter` appends them.
#[test]
fn outer_accessors_in_dotty_order() {
    let out = compile("outerorder");
    let Some(text) = javap(&out, "outerorder.Box$LoudImpl") else { return };
    let accessors: Vec<&str> = text.lines().filter(|l| l.contains("$$$outer()")).map(str::trim).collect();
    let expected = [
        "public final outerorder.Box outerorder$Box$LoudImpl$$$outer();",
        "public final outerorder.Box outerorder$Box$Shown$$$outer();",
        "public final outerorder.Box outerorder$Box$Loud$$$outer();",
    ];
    assert_eq!(accessors, expected, "{text}");
}

/// Static forwarders come in dotty's `NameOrdering`: a default getter after the simple names.
#[test]
fn static_forwarders_in_name_order() {
    let out = compile("forwarderorder");
    let Some(text) = javap(&out, "forwarderorder.Defaults") else { return };
    let methods: Vec<&str> = text.lines().filter(|l| l.contains("public static")).map(str::trim).collect();
    let expected = [
        "public static int later(int, int);",
        "public static int pair();",
        "public static int later$default$2();",
    ];
    assert_eq!(methods, expected, "{text}");
}

/// A bridge comes before the methods of the closures lifted into its class, as in dotty.
#[test]
fn bridges_before_lifted_closures() {
    let out = compile("bridgeorder");
    let Some(text) = javap(&out, "bridgeorder.ListFragable") else { return };
    let methods: Vec<&str> =
        text.lines().filter(|l| l.contains("frags") && l.ends_with(");")).map(str::trim).collect();
    let expected = [
        "public scala.collection.immutable.List<java.lang.String> frags(scala.collection.immutable.List<java.lang.Object>);",
        "public scala.collection.immutable.List frags(java.lang.Object);",
        "private static final scala.collection.IterableOnce frags$$anonfun$1(int);",
        "private static scala.collection.IterableOnce frags$$anonfun$adapted$1(java.lang.Object);",
    ];
    assert_eq!(methods, expected, "{text}");
}

/// A local class's fields for the values it captures come before the `VarHandle`s of its lazy
/// values, as in dotty.
#[test]
fn captured_fields_before_lazy_handles() {
    let out = compile("proxyorder");
    let Some(text) = javap(&out, "proxyorder.Outer$C$1") else { return };
    let field = |l: &&str| l.starts_with("  private") && !l.contains('(') && !l.contains('{');
    let fields: Vec<&str> = text.lines().filter(field).map(str::trim).collect();
    let expected = [
        "private final int k$1;",
        "private static final java.lang.invoke.VarHandle v$lzy1$lzyHandle;",
        "private volatile java.lang.Object v$lzy1;",
    ];
    assert_eq!(fields, expected, "{text}");
}

/// A value class's super accessor comes after its parameter accessors, which follow its
/// `hashCode` and `equals`, as in dotty.
#[test]
fn value_class_super_accessors_after_params() {
    let out = compile("superaccorder");
    let Some(text) = javap(&out, "superaccorder.Name") else { return };
    let method =
        |l: &&str| l.starts_with("  public java.lang.String") || l.starts_with("  public int hashCode");
    let methods: Vec<&str> = text.lines().filter(method).map(str::trim).collect();
    let expected = [
        "public int hashCode();",
        "public java.lang.String s();",
        "public java.lang.String super$shown();",
        "public java.lang.String shown();",
    ];
    assert_eq!(methods, expected, "{text}");
}

/// The inline accessors of an assignment come in dotty's order: the getter of its variable, those
/// of its value, then the setter; that of a reference before that of its qualifier.
#[test]
fn inline_accessors_of_an_assignment_in_dotty_order() {
    let out = compile("accessororder");
    let Some(text) = javap(&out, "accessororder.Box") else { return };
    let accessors: Vec<&str> = text.lines().filter(|l| l.contains("$$inline$")).map(str::trim).collect();
    let expected = [
        "public final T accessororder$Box$$inline$y();",
        "public final T accessororder$Box$$inline$x();",
        "public final void accessororder$Box$$inline$y_$eq(T);",
    ];
    assert_eq!(accessors, expected, "{text}");
    let Some(text) = javap(&out, "accessororder.Nest") else { return };
    let accessors: Vec<&str> = text.lines().filter(|l| l.contains("$$inline$")).map(str::trim).collect();
    let expected = [
        "public final int accessororder$Nest$$inline$v();",
        "public final accessororder.Nest accessororder$Nest$$inline$inner();",
    ];
    assert_eq!(accessors, expected, "{text}");
}

/// The static variables of a Java enum's cases come before the enum class's fields, as dotty
/// enters them before `Memoize` enters the fields.
#[test]
fn enum_case_variables_before_the_fields() {
    let out = compile("enumfields");
    let Some(text) = javap(&out, "enumfields.Planet") else { return };
    let field =
        |l: &&str| l.strip_prefix("  ").is_some_and(|m| !m.starts_with(' ') && !m.contains(['(', '{']));
    let fields: Vec<&str> = text.lines().filter(|l| field(l) && l.ends_with(';')).map(str::trim).collect();
    let expected = [
        "public static enumfields.Planet Mercury;",
        "public static enumfields.Planet Earth;",
        "private final double mass;",
        "private final double k;",
        "private final int m;",
    ];
    assert_eq!(fields, expected, "{text}");
}

/// References dotty keeps in types change no member: the private object of a value class, which
/// its forwarders call, keeps its name; a lambda creating an inner class of a value of its static
/// object, and one casting a captured value as erasure drops it, are static and capture nothing;
/// a local function or class in such an operand still captures its values.
#[test]
fn references_dotty_keeps_in_types_change_no_member() {
    let out = compile("droppedrefs");
    let Some(r) = javap(&out, "droppedrefs.R$") else { return };
    assert!(r.contains("private static final droppedrefs.R$V$ V;"), "{r}");
    let Some(imported) = javap(&out, "droppedrefs.Imported$") else { return };
    let lambda = "private static final droppedrefs.Outer$Inner mk$$anonfun$1(java.lang.String);";
    assert!(imported.contains(lambda), "{imported}");
    let Some(casts) = javap(&out, "droppedrefs.Casts$") else { return };
    assert!(casts.contains("private static final java.lang.Object run$$anonfun$1();"), "{casts}");
    assert!(casts.contains("private final boolean f$1(boolean, int);"), "{casts}");
}

/// As dotty: a hoisted by-name super argument returns `() ?=> T`, whose signature names `T`; the
/// test of an `isEmpty` of type `false` evaluates it and branches on `true`.
#[test]
fn by_name_super_arguments_and_constant_tests_as_dotty() {
    let out = compile("bynamesuperargs");
    let Some(named) = javap_verbose(&out, "bynamesuperargs.Named$") else { return };
    let header = "private static java.lang.String Named$$superArg$1(int);";
    assert!(named.contains(header) && named.contains("// (I)Ljava/lang/String;"), "{named}");
    let Some(digits) = javap(&out, "bynamesuperargs.bynamesuperargs$package$") else { return };
    let ops = member_ops(&digits, "int digits(int)");
    assert!(has_run(&ops, &["invokevirtual", "pop", "iconst_1", "ifeq"]), "{digits}");
}

/// Line marks as dotty writes them: an inlined self reference on the call's line, an object's
/// `<clinit>` on the line its parents end, and a closure's `this` on its method's line.
#[test]
fn outer_references_and_object_inits_on_dotty_lines() {
    let out = compile("outerlines");
    let Some(shown) = javap_verbose(&out, "outerlines.Shown") else { return };
    assert_eq!(member_lines(&shown, "java.lang.String shown()"), ["line 15: 0", "line 15: 5"], "{shown}");
    let Some(crash) = javap_verbose(&out, "outerlines.Crash$") else { return };
    assert_eq!(member_lines(&crash, "static {}"), ["line 22: 0"], "{crash}");
    let Some(wide) = javap_verbose(&out, "outerlines.Wide$") else { return };
    assert_eq!(member_lines(&wide, "static {}"), ["line 26: 0", "line 26: 10"], "{wide}");
}

/// As dotty: the local of an inlined block that ends a block whose value is dropped spans the `pop`
/// of the block's value.
#[test]
fn locals_of_dropped_inlined_blocks_span_the_pop() {
    let out = compile("droppedinlined");
    let Some(text) = javap_verbose(&out, "droppedinlined.O$") else { return };
    let range = text.lines().find_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
        [start, length, _, "m$proxy1", _] => Some(start.parse::<u32>().ok()? + length.parse::<u32>().ok()?),
        _ => None,
    });
    let end = format!("{}: return", range.unwrap_or_else(|| panic!("{text}")));
    assert!(text.lines().any(|l| l.trim() == end), "{text}");
}

/// As dotty: the field of `val _` has no generic signature, its getter has one; the static
/// forwarder of a top-level `val _` comes after those of simple names.
#[test]
fn wildcard_val_fields_have_no_generic_signature() {
    let out = compile("wildcardvals");
    let Some(class) = javap_verbose(&out, "wildcardvals.C") else { return };
    let field = "private final scala.collection.immutable.List _$1;";
    assert!(class.contains(field), "{class}");
    assert!(
        class.contains("private final scala.collection.immutable.List<java.lang.Object> named;"),
        "{class}"
    );
    let Some(forwarders) = javap(&out, "wildcardvals.wildcardvals$package") else { return };
    let (zz, wildcard) = (forwarders.find("int zz()"), forwarders.find("> _$"));
    assert!(zz.is_some_and(|z| wildcard.is_some_and(|w| z < w)), "{forwarders}");
}

/// As dotty: the result of a value class method of type `this.type` stays unboxed.
#[test]
fn value_class_this_type_results_stay_unboxed() {
    let out = compile("valuethistype");
    let Some(text) = javap(&out, "valuethistype.Main$") else { return };
    let ops = member_ops(&text, "int run()");
    assert!(!ops.contains(&"new"), "{text}");
}
