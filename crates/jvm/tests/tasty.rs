//! The jar of tests/jvm/tastylib: its manifest, the TASTy of its top-level classes that their
//! `TASTY` attributes name and our reader reads, and scala-cli compiling
//! tests/jvm/tastylib/user.scala against it.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles tests/jvm/tastylib into the jar tmp/jvm-test/`dir`/geo.jar.
fn geo_jar(dir: &str) -> PathBuf {
    let out = root().join("tmp/jvm-test").join(dir);
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("tmp/jvm-test/<dir>");
    let jar = out.join("geo.jar");
    let source = root().join("tests/jvm/tastylib/tastylib.scala");
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .args(["--main-class", "geo.Shapes", "-d"])
        .arg(&jar)
        .arg(source)
        .output();
    let run = run.expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    jar
}

fn entry(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    zip.by_name(name).unwrap_or_else(|_| panic!("{name} in the jar")).read_to_end(&mut bytes).unwrap();
    bytes
}

#[test]
fn the_jar_holds_a_manifest_and_the_tasty_its_classes_name() {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(geo_jar("tastylib")).unwrap()).unwrap();
    let manifest = String::from_utf8(entry(&mut zip, "META-INF/MANIFEST.MF")).unwrap();
    assert_eq!(
        manifest,
        "Manifest-Version: 1.0\r\nScala-Compiler-Version: 3.9.0\r\nMain-Class: geo.Shapes\r\n\r\n"
    );
    for (class, tasty) in [("Shapes", "Shapes"), ("Rect", "Rect"), ("Shape", "Shape"), ("Cell", "Cell")] {
        let tasty = entry(&mut zip, &format!("geo/{tasty}.tasty"));
        let uuid = tasty::Tasty::parse(&tasty).expect("our TASTy").header.uuid;
        let class = entry(&mut zip, &format!("geo/{class}.class"));
        let attribute = [&[0, 0, 0, 16][..], &uuid].concat();
        assert!(class.windows(attribute.len()).any(|w| w == attribute), "the TASTY attribute of {tasty:?}");
    }
    assert!(zip.by_name("geo/Shapes$.tasty").is_err() && zip.by_name("geo/Rect$.tasty").is_err());
    assert_trees_read_strictly(&mut zip);
}

/// Asserts that our reader reads the trees of each TASTy file in `zip`, a case class's among them,
/// without error or dangling reference.
fn assert_trees_read_strictly(zip: &mut zip::ZipArchive<std::fs::File>) {
    let names: Vec<String> =
        zip.file_names().filter_map(Result::ok).filter(|n| n.ends_with(".tasty")).map(String::from).collect();
    assert!(names.iter().any(|n| n == "geo/Dot.tasty"), "a case class among {names:?}");
    for name in names {
        let bytes = entry(zip, &name);
        let file = tasty::Tasty::parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let trees = file.section("ASTs").expect("an ASTs section").bytes;
        let ast = tasty::Ast::parse(trees).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(ast.dangling_refs(), 0, "{name}");
    }
}

/// The trees, positions, doc comments and flag attributes of TASTy `bytes`.
fn trees_and_flags(bytes: &[u8]) -> [Vec<u8>; 4] {
    let file = tasty::Tasty::parse(bytes).expect("a TASTy file");
    let section = |name| file.section(name).expect(name).bytes.to_vec();
    let attributes = file.attributes().expect("attributes");
    let flags =
        attributes.iter().filter_map(|a| if let tasty::Attribute::Flag(f) = a { Some(*f) } else { None });
    [section("ASTs"), section("Positions"), section("Comments"), flags.collect()]
}

/// The files of tests/jvm/tastylib and the classes of each whose dotty TASTy lies beside them as
/// `<file>-<class>.tasty`, those of `scala.probe` compiled with `-sourceroot` at the repository's
/// root.
const DOTTY_TASTY: &[(&str, &[&str])] = &[
    ("captures", &["Break"]),
    ("captures38", &["Break"]),
    ("inferredcaptures", &["Lambdas", "Locals"]),
    ("inferredcaptures2", &["Generic", "Conds", "Overrides", "Closures", "Outer"]),
    ("selectorannotations", &["scala/probe/Selectors"]),
    (
        "nestedannotations",
        &["scala/probe/Cell", "scala/probe/Concat", "scala/probe/Ops", "scala/probe/Patterns"],
    ),
    ("superaccessorannotations", &["scala/probe/Lengths", "scala/probe/Sizes"]),
    ("uncheckedtypeargs", &["scala/probe/Converter", "scala/probe/Entries"]),
    ("patterndefs", &["scala/probe/Chains"]),
    ("captureproxy", &["scala/probe/Proxy"]),
    ("capturesuper", &["scala/probe/SeqViews"]),
    ("nestedcaptures", &["scala/probe/Outer"]),
    ("genericsuperaccessors", &["scala/probe/GenericLengths", "scala/probe/GenericSizes"]),
    ("typeparamannotations", &["scala/probe/TgLengths", "scala/probe/TgGeneric"]),
    (
        "inlineaccessors",
        &[
            "scala/probe/Counter",
            "scala/probe/Counters",
            "scala/probe/Outer",
            "scala/probe/Derived",
            "scala/probe/Steps",
        ],
    ),
    ("constructors", &["scala/probe/Base", "scala/probe/Derived"]),
    ("beanproperties", &["scala/probe/Beans"]),
    ("caseclasses", &["scala/probe/Pair", "scala/probe/Words"]),
    ("views", &["scala/probe/Views"]),
    ("widenedargs", &["W"]),
    ("typercaptures", &["G", "Mk", "ByNames", "ByNameArgs"]),
    ("lambdabounds", &["scala/probe/LambdaBounds"]),
    ("witnessnames", &["scala/probe/WitnessNames"]),
    ("seencaptures", &["Q", "R"]),
    ("librarycaptures", &["scala/probe/Appending", "scala/probe/LibCaptures"]),
    ("thiscaptures", &["Node", "Plain", "Ops", "Ser"]),
    ("depsets", &["DepSets", "Slide"]),
    ("selfmatches", &["Ops"]),
    (
        "flowcaptures",
        &[
            "scala/probe/Conc",
            "scala/probe/Ops",
            "scala/probe/Flows",
            "scala/probe/Holder",
            "scala/probe/SubHolder",
            "scala/probe/Paths",
        ],
    ),
    ("closurecaptures", &["Closures"]),
    ("fieldcaptures", &["C", "D", "E", "F", "H"]),
    ("casecaptures", &["C", "G", "H", "W", "O"]),
    ("dependentcases", &["S", "O"]),
    ("quotedmatchaliases", &["QuotedMatchAliases"]),
    ("wildcardmembers", &["WildcardMembers"]),
    ("newarrays", &["NewArrays"]),
    ("anymembers", &["AnyMembers"]),
    ("inheritedresults", &["InheritedResults"]),
    ("wildcardselections", &["WildcardSelections"]),
    ("valueclasses", &["Count", "Name"]),
    ("implicitclasses", &["Wrappers"]),
    ("secondaryctors", &["Refs"]),
    ("mirrorparents", &["Star", "Mark", "Solo"]),
    ("metatargets", &["MetaTargets"]),
    ("doccomments", &["scala/probe/Documented", "scala/probe/Shape"]),
    ("annotatedsetters", &["Tree"]),
    ("pkgimplicits", &["other/Outside", "probe/lib/Inside"]),
    ("multivals", &["MultiVals"]),
    ("inlinedshares", &["InlinedShares"]),
    ("parentimplicits", &["Derived", "Plain"]),
    ("genericimplicits", &["GenericImplicits"]),
    ("nestedmirrors", &["p/Refs"]),
    ("shadowedparams", &["LockImpl"]),
    ("parammembers", &["p/IntBuf"]),
    ("wildcardbounds", &["Puts"]),
    ("patternannotations", &["PatternAnnotations", "SwitchCases"]),
    ("inlinevarargs", &["InlineVarargs"]),
    ("capturedbounds", &["Captures"]),
    ("sharedtrees", &["R", "C", "K", "G", "Exports", "Meters", "Parts"]),
    ("javaenums", &["Col"]),
    ("summonedmirrors", &["S", "Summoned"]),
    ("skolems", &["Skolems"]),
    ("gadtreductions", &["GadtMatches"]),
    ("patternbounds", &["Arity", "Kinds", "Nested"]),
    ("bindtwice", &["bindtwice"]),
    ("contextresults", &["ctxlib/ContextResults", "ctxlib/Holder"]),
    ("canthrow", &["CanThrow"]),
    ("madepositions", &["Stamped", "Base", "Hash", "Holder", "Ranges"]),
    ("unitvalueclasses", &["scala/probe/UnitValue", "scala/probe/UnitUses"]),
    ("experimentalcompanions", &["Marked", "Reasoned", "Outer"]),
    (
        "mappedannotations",
        &[
            "scala/probe/Base",
            "scala/probe/Sub",
            "scala/probe/Over",
            "scala/probe/Explicit",
            "scala/probe/Mapped",
            "scala/probe/Inlines",
            "scala/probe/Runs",
        ],
    ),
    ("annotatedskolems", &["AnnotatedSkolems"]),
    ("kindsummon", &["KindSummon"]),
];

/// The trees, positions and flag attributes of the classes of `DOTTY_TASTY` are dotty's: the
/// field `label: Label[T]^{}` of captures.scala keeps its capture set as a type and, under source
/// 3.8, as `new retains[Nothing]()`; inferred types of inferredcaptures.scala keep the capture
/// sets of the types they are inferred from, emptied, those of inferredcaptures2.scala through
/// generic calls, conditionals, matches and closures, a type argument none from an argument whose
/// capture sets are only around it, a type argument the top capture set only of a path argument
/// (widenedargs.scala), the typer's own inferred types in typercaptures.scala, and an overriding member's its overridden member's as they
/// are, their `this` seen from the overriding class (seencaptures.scala), a library member's
/// capture sets (librarycaptures.scala) seen from the class and with the overriding member's or
/// the super accessor's parameters, the type of `this` its class's self type with the self
/// type's capture set (thiscaptures.scala), a typed pattern's or `new`'s written capture set
/// naming a method's or class's parameter as it is, its pattern variable's emptied
/// (depsets.scala), a match on `this` has its class's self type with the capture set as selector
/// type (selfmatches.scala), a flow cast or member type keeps a set naming enclosing definitions
/// or a path, seen from the path selected on (flowcaptures.scala), a closure's inferred function
/// type marks parameters with capture sets `@declared`, each its own type but for a dependent
/// function type's parent, and is dependent if its result's sets name them
/// (closurecaptures.scala), a by-name argument to a result whose set names the parameter keeps
/// the argument's set in the type argument (`ByNameArgs` of typercaptures.scala), a field's
/// written set names the fields for the constructor's parameters (fieldcaptures.scala), and a
/// case class's `copy`, `apply` and `fromProduct` their own parameters and values for them
/// (casecaptures.scala), also in path-dependent types (dependentcases.scala);
/// annotated types take the annotation tree of their own
/// origin in match selectors and patterns, inferred types, super accessors and inline accessors,
/// in super accessors with their class's type parameters seen from the accessor's class; secondary constructors have their own type parameters and parameters passed on to the
/// superclass are its parameters' aliases; `@BeanProperty` values get their bean accessors;
/// synthesized case class members refer to package members through the package's `this`, and
/// numeric widenings their companion through the prefix of the widened type; a type lambda
/// written as a wildcard's bound pickles without variances; a type with context bounds keeps its
/// `@WitnessNames` annotation; a member seen through a subclass's wildcard argument has the
/// wildcard's bound where the parameter is variant (wildcardmembers.scala), `new Array` the
/// constructor signature ending in `Object` (newarrays.scala), the members of `Any` refer to
/// classes through their package's `this` (anymembers.scala), and an inherited result type comes
/// from the parents' base types intersected in order (inheritedresults.scala), and a selection on
/// a prefix with a wildcard argument is approximated (wildcardselections.scala), and a value class
/// calls `AnyVal`'s constructor signed with result `Object` and its `hashCode` refers to its value
/// by name (valueclasses.scala), an implicit class's conversion method shares its parameters'
/// type trees with the constructor's (implicitclasses.scala), a secondary constructor its type
/// parameters' bounds as far as they name no type parameter (secondaryctors.scala), a case
/// object's `Mirror.Singleton` parent sits at the end of its constructor's and parents' spans,
/// also where they are synthetic (mirrorparents.scala),
/// and of two annotations of one class a parameter or value keeps
/// those meant for it (metatargets.scala), and each documented definition, local ones, auxiliary
/// constructors, both halves of an object and a variable's setter among them, has its doc comment
/// in the Comments section (doccomments.scala), a variable's setter parameter takes the
/// annotation tree of the variable's type tree (annotatedsetters.scala), a package object's
/// implicit, also one it inherits, found in its package or through an import refers to it through
/// the package (pkgimplicits.scala), and the variables
/// of `val x, y: T` share one type tree and those of `val x, y = e` the identifiers and literals
/// of `e` (multivals.scala), and the expansions of an inline method share the trees of its body
/// they leave unchanged (inlinedshares.scala), and an implicit class parameter passed to a parent
/// call is the constructor's parameter (parentimplicits.scala), and a generic implicit class's
/// conversion shares its result type's arguments with its `new` (genericimplicits.scala), and the
/// `MirroredMonoType` of a case class in an object refers to it through the object's path
/// (nestedmirrors.scala), and a class parameter hiding an inherited Scala method without
/// parameters is an identifier (shadowedparams.scala), and a type member selected from a class
/// parameter of an applied class refers to the member of the argument's class
/// (parammembers.scala), and a typed pattern's wildcard arguments take their bounds from the
/// selector's wildcard arguments (wildcardbounds.scala), and a type argument inferred from a
/// partial function, its receiver or an implicit argument takes the annotation tree of the typed
/// pattern among several of its class, and a pattern of a match on a case's variable that of
/// the variable's selector (patternannotations.scala), and an inline accessor's repeated
/// parameter has type `<repeated>[T]` and is passed on as it is (inlinevarargs.scala), and a
/// captured wildcard's bounds keep the narrower of its own and its parameter's
/// (capturedbounds.scala), and a type argument inferred from an argument and an expected type
/// with their own `@uncheckedVariance` trees drops the annotation (uncheckedtypeargs.scala), and
/// each default getter of a case class's `copy` has its own `@uncheckedVariance` type, an enum's
/// lookup methods share its `this`, case values, class reference and `ordinal`, export
/// forwarders the export's path, and an extension's methods its parameters' type trees, or of
/// a `List[T]`, `Int => Int` or `Int*` only the parts typed alike in place (sharedtrees.scala),
/// and an enum extending `java.lang.Enum` calls its constructor signed without the name and
/// ordinal (javaenums.scala), and a skolem is shared by itself while pickled as its info, and the
/// `@unchecked` of a sum mirror's `ordinal` has no position (summonedmirrors.scala), and types
/// over two skolems with the same info are not shared (skolems.scala), and a value whose match
/// type reduces only by a case's GADT bounds is not cast, but one conforming to a match type
/// reducing by them is, to a target keeping a match alias (gadtreductions.scala), and a type pattern's
/// variable has its class's or alias's parameter bounds as they are, seen from the pattern type's
/// prefix (patternbounds.scala), of a type pattern's variable each annotated type argument
/// takes the annotation tree of its own type tree (bindtwice.scala), and a method whose
/// right-hand side is a context closure is annotated `ContextResultCount` before its other
/// annotations (contextresults.scala), a method with a `throws` result a context closure whose
/// parameter has the unique name `x$1` of separator `contextual$` and a type whose `@ErasedParam`
/// has no position, or of a context function result written in the file, also in an alias, the
/// position of its parameter there, and a `try` its `canThrow$1` capability at the body's span as written, also an infix one, and the body's
/// `apply` signed (canthrow.scala), and the `@uncheckedVariance` of a default getter's type
/// sits at the getter, also in a value lifted from its call, the `@RuntimeChecked` of a pattern
/// definition's selector over the selector as written, `x op= (e)` and `xs(i) = (e)` with the
/// parentheses, and the class name of an inlined `this` has its own (madepositions.scala), and a
/// value class over `Unit` and a method returning a type bounded by `Unit` are signed with result
/// `BoxedUnit`, the class's `hashCode` calls its value's (unitvalueclasses.scala), and the
/// companion object of an `@experimental` class, also a nested one, carries a copy of that
/// annotation with its message (experimentalcompanions.scala), and a trait's inline accessor of a
/// default getter has dotty's derived name (`Steps` of inlineaccessors.scala), and `Type` takes
/// a type constructor with bounded parameters, `Tuple.Concat` (kindsummon.scala).
/// Needs a JDK (java on the PATH), as dotty's did.
#[test]
fn probes_pickle_as_dotty_s() {
    if Command::new("java").arg("-version").output().is_err() {
        return;
    }
    in_parallel(DOTTY_TASTY, |&(name, classes)| {
        let out = root().join("tmp/jvm-test").join(name);
        let _ = std::fs::remove_dir_all(&out);
        let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
            .current_dir(root())
            .arg("-d")
            .arg(&out)
            .arg(format!("tests/jvm/tastylib/{name}.scala"))
            .output()
            .expect("running scivolo-jvm");
        assert!(run.status.success(), "{name}: {}", String::from_utf8_lossy(&run.stderr));
        for class in classes.iter() {
            let ours = std::fs::read(out.join(format!("{class}.tasty")));
            let simple = class.rsplit('/').next().expect("a class name");
            let theirs = std::fs::read(root().join(format!("tests/jvm/tastylib/{name}-{simple}.tasty")));
            let ours = ours.unwrap_or_else(|e| panic!("{name}: our {class}.tasty: {e}"));
            let theirs = theirs.unwrap_or_else(|e| panic!("{name}: dotty's {class}.tasty: {e}"));
            assert!(
                trees_and_flags(&ours) == trees_and_flags(&theirs),
                "{name}'s {class}.tasty differs from dotty's"
            );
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

/// The trees of `V` of tests/jvm/tastylib/casecaptures.scala, whose repeated parameter has a
/// capture set naming another parameter, are dotty's: `fromProduct` ascribes its `Seq` value the
/// repeated type. Needs a JDK (java on the PATH), as dotty's did.
#[test]
fn annotated_repeated_case_params_pickle_as_dotty_s() {
    if Command::new("java").arg("-version").output().is_err() {
        return;
    }
    let out = root().join("tmp/jvm-test/casecaptures-v");
    let _ = std::fs::remove_dir_all(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .arg("-d")
        .arg(&out)
        .arg("tests/jvm/tastylib/casecaptures.scala")
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let ours = std::fs::read(out.join("V.tasty")).expect("our TASTy");
    let theirs = std::fs::read(root().join("tests/jvm/tastylib/casecaptures-V.tasty")).expect("dotty's");
    assert!(trees_and_flags(&ours)[0] == trees_and_flags(&theirs)[0], "V.tasty's trees differ from dotty's");
}

/// An extern object's extension method compiled for the JVM against nativelib has no
/// `@nonExtern`, as in dotty's TASTy without Scala Native's compiler plugin (externobjects.scala).
#[test]
fn extern_objects_pickle_as_dotty_s_without_native_interop() {
    let Ok(nativelib) = libs::jar("nativelib") else { return };
    if Command::new("java").arg("-version").output().is_err() {
        return;
    }
    let out = root().join("tmp/jvm-test/externobjects");
    let _ = std::fs::remove_dir_all(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .arg("--cp")
        .arg(&nativelib)
        .arg("-d")
        .arg(&out)
        .arg("tests/jvm/tastylib/externobjects.scala")
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let ours = std::fs::read(out.join("CMath.tasty")).expect("our TASTy");
    let theirs = std::fs::read(root().join("tests/jvm/tastylib/externobjects-CMath.tasty")).expect("dotty's");
    assert!(trees_and_flags(&ours) == trees_and_flags(&theirs), "CMath.tasty differs from dotty's");
}

/// Compiles tests/jvm/basetypes/`name`.scala.
fn compile_base_types_probe(name: &str) -> std::process::Output {
    let out = root().join("tmp/jvm-test/basetypes").join(name);
    let _ = std::fs::remove_dir_all(&out);
    Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .arg("-d")
        .arg(&out)
        .arg(format!("tests/jvm/basetypes/{name}.scala"))
        .output()
        .expect("running scivolo-jvm")
}

/// A wildcard argument reaching an invariant place under a selection or a type lambda gives no
/// exact base type: `Sub[?]` is no `Box[Outer[?]#In]`, which would let `Box.v` take another
/// `Outer`'s `In`.
#[test]
fn wildcards_under_selections_and_lambdas_are_not_exact_base_types() {
    for name in ["wildcardselection", "wildcardlambda"] {
        assert!(!compile_base_types_probe(name).status.success(), "{name} compiled");
    }
}

/// Parents whose base types depend on each other are dotty's error E046, not a stack overflow or
/// an accepted program.
#[test]
fn cyclic_base_types_are_rejected() {
    let run = compile_base_types_probe("cyclicbases");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(run.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Cyclic reference involving trait Base"), "{stderr}");
}

/// A capture-checked file compiled before a plain one in one unit keeps its capture sets, and
/// the plain one gets none: both pickle as dotty's compiled apart.
#[test]
fn capture_sets_are_kept_per_file() {
    let out = root().join("tmp/jvm-test/mixedcaptures");
    let _ = std::fs::remove_dir_all(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .arg("-d")
        .arg(&out)
        .args(["tests/jvm/tastylib/typercaptures.scala", "tests/jvm/tastylib/plainiterators.scala"])
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    for (name, class) in [("typercaptures", "G"), ("plainiterators", "PlainIterators")] {
        let ours = std::fs::read(out.join(format!("{class}.tasty"))).expect("our TASTy");
        let theirs = std::fs::read(root().join(format!("tests/jvm/tastylib/{name}-{class}.tasty")));
        let same = trees_and_flags(&ours) == trees_and_flags(&theirs.expect("dotty's"));
        assert!(same, "{class}.tasty differs from dotty's");
    }
}

/// The annotated types of tests/jvm/tastylib/annotlib.jar, dotty's classes of annotlib/, keep
/// their library's annotation trees in the TASTy of libraryannotations.scala as in dotty's, each
/// type its own, also in a super accessor, one that refers to a parameter mapped with its type
/// (librarydependent.scala, #933), and in the quotes of quotedannotations.scala.
#[test]
fn library_annotations_pickle_as_dotty_s() {
    let out = root().join("tmp/jvm-test/libraryannotations");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("tmp/jvm-test/libraryannotations");
    let compile = |source: &str| {
        Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
            .current_dir(root())
            .args(["--cp", "tests/jvm/tastylib/annotlib.jar", "-d"])
            .arg(&out)
            .arg(source)
            .output()
            .expect("running scivolo-jvm")
    };
    for (name, classes) in
        [("libraryannotations", &["Uses", "Reversed"][..]), ("librarydependent", &["Dependent"])]
    {
        let run = compile(&format!("tests/jvm/tastylib/{name}.scala"));
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        for class in classes {
            let ours = std::fs::read(out.join(format!("scala/probe/{class}.tasty"))).expect("our TASTy");
            let theirs = root().join(format!("tests/jvm/tastylib/{name}-{class}.tasty"));
            let theirs = std::fs::read(theirs).expect("dotty's");
            assert!(trees_and_flags(&ours) == trees_and_flags(&theirs), "{class}.tasty differs from dotty's");
        }
    }

    let run = compile("tests/jvm/tastylib/quotedannotations.scala");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let ours = std::fs::read(out.join("quotedannotations$package$.class")).expect("our class");
    let theirs = std::fs::read_to_string(root().join("tests/jvm/tastylib/quotedannotations.quotes"))
        .expect("dotty's pickled quotes");
    for quote in theirs.lines().map(str::as_bytes) {
        assert!(ours.windows(quote.len()).any(|w| w == quote), "a quote differs from dotty's");
    }
}

/// The splices of tests/jvm/tastylib/pathquotes.scala, of types `b.T` through a parameter `b`,
/// pickle as holes of their bounds as seen from `b`, `Int` and `String`, as dotty's quotes in
/// pathquotes.quotes, from the class file of `just jvm-fixture tests/jvm/tastylib/pathquotes.scala`.
#[test]
fn path_typed_splices_pickle_as_dotty_s() {
    assert_quotes_as_dotty_s("pathquotes", "pathquotes$package$");
}

/// The quote of tests/jvm/tastylib/enumquotes.scala, which defines an enum, gives it the `@Child`
/// annotations of its cases and selects the parameterless `ordinal` without an application, as
/// dotty's quote in enumquotes.quotes, from the class file of
/// `just jvm-fixture tests/jvm/tastylib/enumquotes.scala` (#676).
#[test]
fn quoted_enums_pickle_as_dotty_s() {
    assert_quotes_as_dotty_s("enumquotes", "EnumQuotes$");
}

/// The quote of tests/jvm/tastylib/exportquotes.scala, whose local object exports a value's
/// methods, shares the export's path with the forwarders as dotty's quote in exportquotes.quotes,
/// from the class file of `just jvm-fixture tests/jvm/tastylib/exportquotes.scala` (#590).
#[test]
fn quoted_export_forwarders_pickle_as_dotty_s() {
    assert_quotes_as_dotty_s("exportquotes", "ExportQuotes$");
}

/// The quote of the inline method of tests/jvm/tastylib/inlinedquote.scala, inlined into `user`,
/// pickles its enum as the method's body was typed, with its `@Child` annotations, without the
/// synthetic members and with each mirror parent twice, as dotty's quote in inlinedquote.quotes,
/// from the class file of `just jvm-fixture tests/jvm/tastylib/inlinedquote.scala` (#683).
#[test]
fn inlined_quotes_pickle_as_dotty_s() {
    assert_quotes_as_dotty_s("inlinedquote", "InlinedQuote$");
}

/// The quote of tests/jvm/tastylib/inlinedtransparentquote.scala, a transparent inline method's
/// expanded while `user` is typed, pickles as dotty's in inlinedtransparentquote.quotes, from the
/// class file of `just jvm-fixture tests/jvm/tastylib/inlinedtransparentquote.scala`: with the
/// `@Child` annotations of the copied enum (#683).
#[test]
fn transparent_inlined_quotes_pickle_as_dotty_s() {
    assert_quotes_as_dotty_s("inlinedtransparentquote", "InlinedTransparentQuote$");
}

/// The quote of tests/jvm/tastylib/inlinedmirrorquote.scala, inlined into `user`, pickles its
/// anonymous sum mirror with `Mirror.Sum` once, as dotty's quote in inlinedmirrorquote.quotes,
/// from the class file of `just jvm-fixture tests/jvm/tastylib/inlinedmirrorquote.scala` (#683).
#[test]
fn inlined_anonymous_mirrors_in_quotes_pickle_as_dotty_s() {
    assert_quotes_as_dotty_s("inlinedmirrorquote", "InlinedMirrorQuote$");
}

/// The quotes of tests/jvm/tastylib/nestedquotes.scala, a sealed trait in a quote within a
/// quote's splice, hold as many annotations as dotty's in nestedquotes.quotes, from the class
/// file of `just jvm-fixture tests/jvm/tastylib/nestedquotes.scala`: its `@Child`s once (#676).
#[test]
fn sealed_classes_in_nested_quotes_have_their_children_once() {
    let ours = compiled_class("nestedquotes", "NestedQuotes$");
    let theirs = std::fs::read_to_string(root().join("tests/jvm/tastylib/nestedquotes.quotes"))
        .expect("dotty's quotes");
    let mut ours: Vec<usize> = quotes_in(&ours).iter().map(|q| annotations_in(q)).collect();
    let mut theirs: Vec<usize> = theirs.lines().map(|q| annotations_in(q.as_bytes())).collect();
    ours.sort();
    theirs.sort();
    assert_eq!(ours, theirs);
}

/// The Base64 quotes in class file `class`.
fn quotes_in(class: &[u8]) -> Vec<&[u8]> {
    let is_base64 = |b: &u8| b.is_ascii_alphanumeric() || b"+/=".contains(b);
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = class[at..].windows(6).position(|w| w == b"XKGrH5") {
        let start = at + i;
        let len = class[start..].iter().take_while(|b| is_base64(b)).count();
        out.push(&class[start..start + len]);
        at = start + len;
    }
    out
}

/// The number of `ANNOTATION` nodes in Base64 quote `quote`.
fn annotations_in(quote: &[u8]) -> usize {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let (mut bytes, mut acc, mut bits) = (Vec::new(), 0u32, 0);
    for &c in quote.iter().filter(|&&c| c != b'=') {
        acc = (acc << 6 | value(c) as u32) & 0xFFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((acc >> bits) as u8);
        }
    }
    let file = tasty::Tasty::parse(&bytes).expect("a quote's TASTy");
    let ast = tasty::Ast::parse(file.section("ASTs").expect("trees").bytes).expect("its trees");
    ast.nodes().filter(|(_, n)| n.tag == tasty::tags::ANNOTATION).count()
}

/// Compiles tests/jvm/tastylib/`name`.scala and asserts that class file `class` holds each quote
/// of `name`.quotes, dotty's.
fn assert_quotes_as_dotty_s(name: &str, class: &str) {
    let ours = compiled_class(name, class);
    let theirs = std::fs::read_to_string(root().join(format!("tests/jvm/tastylib/{name}.quotes")))
        .expect("dotty's quotes");
    for quote in theirs.lines().map(str::as_bytes) {
        assert!(ours.windows(quote.len()).any(|w| w == quote), "a quote differs from dotty's");
    }
}

/// Compiles tests/jvm/tastylib/`name`.scala into tmp/jvm-test/`name` and reads class file `class`.
fn compiled_class(name: &str, class: &str) -> Vec<u8> {
    let out = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .arg("-d")
        .arg(&out)
        .arg(format!("tests/jvm/tastylib/{name}.scala"))
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    std::fs::read(out.join(format!("{class}.class"))).expect("our class")
}

/// Compiles tests/jvm/tastylib/`dir`/lib.scala, then use.scala against its TASTy, into
/// tmp/jvm-test/`dir`; the output of `Use` on `java -Xverify:all`, `None` without java.
fn lib_and_use_output(dir: &str) -> Option<String> {
    let out = root().join("tmp/jvm-test").join(dir);
    let _ = std::fs::remove_dir_all(&out);
    let lib = out.join("lib");
    compile_fixture(dir, &lib, &[], "lib");
    use_output(dir, &out, &lib)
}

/// Compiles tests/jvm/tastylib/`dir`/`source`.scala with `flags` into `dest`.
fn compile_fixture(dir: &str, dest: &Path, flags: &[&str], source: &str) {
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .args(flags)
        .arg("-d")
        .arg(dest)
        .arg(format!("tests/jvm/tastylib/{dir}/{source}.scala"))
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// Compiles tests/jvm/tastylib/`dir`/use.scala against library `lib` into `out`/use; the output
/// of `Use` on `java -Xverify:all`, `None` without java.
fn use_output(dir: &str, out: &Path, lib: &Path) -> Option<String> {
    let user = out.join("use");
    compile_fixture(dir, &user, &["--cp", lib.to_str().expect("a path")], "use");
    run_use(&user, lib)
}

/// The output of `Use` of `user` against library `lib` on `java -Xverify:all`, `None` without java.
fn run_use(user: &Path, lib: &Path) -> Option<String> {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return None;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", user.display(), lib.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// The quotes of the inline methods of tests/jvm/tastylib/libquotes/lib.scala, read from its
/// TASTy, inline into use.scala with their splices and inline calls kept, and pickle with
/// lib.scala as their source: the quotes in `IncImpl$.class` are use.quotes, dotty's, from
/// `scala-cli --power compile -S 3.9.0 --workspace . -O -sourceroot -O $PWD` of lib.scala, then
/// use.scala against it, at the repository's root; `Thrice` of the empty package is not shared
/// with its module class's prefix (#454). run.scala expands the macros of use.scala read back
/// from our TASTy (#381).
#[test]
fn library_quotes_with_splices_inline_and_pickle_as_dotty_s() {
    let (dir, out) = ("libquotes", root().join("tmp/jvm-test/libquotes"));
    let _ = std::fs::remove_dir_all(&out);
    let (lib, user, main) = (out.join("lib"), out.join("use"), out.join("run"));
    compile_fixture(dir, &lib, &[], "lib");
    let lib_cp = lib.to_str().expect("a path");
    compile_fixture(dir, &user, &["--cp", lib_cp], "use");
    let ours = std::fs::read(user.join("IncImpl$.class")).expect("our class");
    let theirs =
        std::fs::read_to_string(root().join("tests/jvm/tastylib/libquotes/use.quotes")).expect("dotty's");
    for quote in theirs.lines().map(str::as_bytes) {
        assert!(ours.windows(quote.len()).any(|w| w == quote), "a quote differs from dotty's");
    }
    compile_fixture(dir, &main, &["--cp", lib_cp, "--cp", user.to_str().expect("a path")], "run");
    if Command::new("java").arg("-version").output().is_err() {
        return;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}:{}", main.display(), user.display(), lib.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Run"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "58\n");
}

/// The expansion in tests/jvm/tastylib/libinlines/use.scala of a transparent inline method read
/// from lib.scala's TASTy keeps the `this` of the empty package of each `Thrice` apart, as dotty
/// does: dotty-Use.tasty from `scala-cli --power compile -S 3.9.0 -O -sourceroot -O $PWD` of
/// lib.scala, then use.scala against it, at the repository's root (#454).
#[test]
fn library_inline_bodies_pickle_as_dotty_s() {
    let output = lib_and_use_output("libinlines");
    let out = root().join("tmp/jvm-test/libinlines/use");
    let ours = std::fs::read(out.join("Use.tasty")).expect("our TASTy");
    let theirs =
        std::fs::read(root().join("tests/jvm/tastylib/libinlines/dotty-Use.tasty")).expect("dotty's");
    assert!(trees_and_flags(&ours) == trees_and_flags(&theirs), "Use.tasty differs from dotty's");
    assert!(output.as_deref().is_none_or(|o| o == "9\n"), "{output:?}");
}

/// The closures of tests/jvm/tastylib/erasedlib/use.scala passed for context function parameters
/// read from lib.scala's TASTy have the `@ErasedParam` of their parameters without position, as
/// dotty's: dotty-Use.tasty from `scala-cli --power compile -S 3.9.0 -O -sourceroot -O $PWD` of
/// lib.scala, then use.scala against it, at the repository's root (#686).
#[test]
fn library_erased_context_params_pickle_as_dotty_s() {
    let out = root().join("tmp/jvm-test/erasedlib");
    let _ = std::fs::remove_dir_all(&out);
    let (lib, user) = (out.join("lib"), out.join("use"));
    compile_fixture("erasedlib", &lib, &[], "lib");
    compile_fixture("erasedlib", &user, &["--cp", lib.to_str().expect("a path")], "use");
    let ours = std::fs::read(user.join("Use.tasty")).expect("our TASTy");
    let theirs = std::fs::read(root().join("tests/jvm/tastylib/erasedlib/dotty-Use.tasty")).expect("dotty's");
    assert!(trees_and_flags(&ours) == trees_and_flags(&theirs), "Use.tasty differs from dotty's");
}

/// The macros of tests/jvm/tastylib/macrodefs/lib.scala pickle their splices and quotes as
/// `SPLICE` and `QUOTE` trees, as does the inline method of `Quoting`, and the types of `Impl`
/// share `scala.quoted` as dotty does: `Mac.tasty`, `Quoting.tasty` and `Impl.tasty` are dotty's,
/// the `dotty-` files from `scala-cli --power compile -S 3.9.0 -O -sourceroot -O $PWD` of
/// lib.scala at the repository's root (#381). use.scala expands them read back from that TASTy,
/// and inlines the quote of the inline method `Quoting.one`.
#[test]
fn macro_splices_and_quotes_pickle_as_dotty_s() {
    let output = lib_and_use_output("macrodefs");
    let dir = root().join("tests/jvm/tastylib/macrodefs");
    for class in ["Mac", "Quoting", "Impl"] {
        let ours =
            std::fs::read(root().join(format!("tmp/jvm-test/macrodefs/lib/{class}.tasty"))).expect("ours");
        let theirs = std::fs::read(dir.join(format!("dotty-{class}.tasty"))).expect("dotty's");
        assert!(ours == theirs, "{class}.tasty differs from dotty's");
    }
    if let Some(out) = output {
        assert_eq!(out, "HI\nhey!\n");
    }
}

/// The macros of tests/jvm/tastylib/sealedchildren/lib.scala, expanding while use.scala is typed
/// (a transparent macro, a macro inside `typeChecks`), see the children of sealed traits defined
/// later in the file, in the order of their definitions, and a sum mirror their ordinals (#886);
/// a companion object defined after the children moves none of them, also in a sum mirror's
/// labels; a macro and a macro annotation see a local child as the sealed trait itself, at its
/// definition: dotty prints the same.
#[test]
fn macros_while_typing_see_later_sealed_children() {
    if let Some(out) = lib_and_use_output("sealedchildren") {
        let after = "First,Second\n(First,Second)\nOpened,Inside\nOpened,Inside\n";
        assert_eq!(
            out,
            format!("false\nBlue,Red\nCircle,Sq,Tri\n1\nfalse\nBlue,Red\nCircle,Sq,Tri\n{after}")
        );
    }
}

/// The macro of tests/jvm/tastylib/javachildren/lib.scala lists `Symbol.children` of a sealed JDK
/// interface, its `PermittedSubclasses` last first, of a JDK enum, its constants, and of the
/// sealed interface and the enum of the Java sources beside use.scala, the nested classes in their
/// order (#888): dotty prints the same on JDK 21.
#[test]
fn macro_children_of_java_classes_come_from_class_files() {
    let out = root().join("tmp/jvm-test/javachildren");
    let _ = std::fs::remove_dir_all(&out);
    let lib = out.join("lib");
    compile_fixture("javachildren", &lib, &[], "lib");
    let java = ["tests/jvm/tastylib/javachildren/Shape.java", "tests/jvm/tastylib/javachildren/Color.java"];
    let flags = [&["--cp", lib.to_str().expect("a path")][..], &java].concat();
    let user = out.join("use");
    compile_fixture("javachildren", &user, &flags, "use");
    let Some(out) = run_use(&user, &lib) else { return };

    let descs = "java.lang.String,java.lang.Long,java.lang.Integer,java.lang.Float,\
                 java.lang.constant.DynamicConstantDesc,java.lang.Double,\
                 java.lang.constant.MethodTypeDesc,java.lang.constant.MethodHandleDesc,\
                 java.lang.constant.ClassDesc";
    let units = ["NANOSECONDS", "MICROSECONDS", "MILLISECONDS", "SECONDS", "MINUTES", "HOURS", "DAYS"];
    let units = units.map(|u| format!("java.util.concurrent.TimeUnit$.{u}")).join(",");
    let shapes = "jsrc.Shape$.Circle,jsrc.Shape$.Square,jsrc.Shape$.Tri";
    let colors = "jsrc.Color$.RED,jsrc.Color$.GREEN,jsrc.Color$.BLUE";
    assert_eq!(out, format!("{descs}\n{units}\n{shapes}\n{colors}\n"));
}

/// A named tuple type of tests/jvm/tastylib/exportedaliases/lib.scala, read from its TASTy, reduces
/// through the export forwarders of match type aliases: use.scala selects a field of it.
#[test]
fn exported_match_aliases_reduce_from_tasty() {
    if let Some(out) = lib_and_use_output("exportedaliases") {
        assert_eq!(out, "1\n");
    }
}

/// The methods with context function results of tests/jvm/tastylib/contextlib/lib.scala, read
/// from its TASTy, take the context parameters as their own, as their class files do (#629).
#[test]
fn context_results_read_from_tasty_are_parameters() {
    if let Some(out) = lib_and_use_output("contextlib") {
        assert_eq!(out, "4\n14\n");
    }
}

/// The methods with context function and `throws` results that classes of
/// tests/jvm/tastylib/contextinherit/use.scala inherit from lib.scala, override and call by
/// `super` have the names and types of dotty's class files (#1547, #1549): ours of use.scala
/// against our library and dotty's, dotty's against our library, and both files in one run of two
/// processes print what dotty's print (`dotty-lib.jar` and `dotty-use.jar`: the classes of
/// `scalac -experimental` 3.9.0 of lib.scala, then of use.scala against them).
#[test]
fn inherited_context_results_fit_dotty_s() {
    let dir = "contextinherit";
    let expected = fits_dotty(dir);

    let one = root().join("tmp/jvm-test/contextinherit-one");
    let _ = std::fs::remove_dir_all(&one);
    let flags = ["--processes", "2", "tests/jvm/tastylib/contextinherit/lib.scala"];
    compile_fixture(dir, &one, &flags, "use");
    let output = run_use(&one, &one);
    assert!(output.is_none_or(|o| o == expected));
}

/// Polymorphic functions with context parameters pass between tests/jvm/tastylib/polycontexts/lib.scala
/// and use.scala, each compiled by us or by `scalac` 3.9.0 (#1596).
#[test]
fn polymorphic_context_functions_fit_dotty_s() {
    fits_dotty("polycontexts");
}

/// tests/jvm/tastylib/opaquebounds/use.scala matches on opaque types of lib.scala by the bounds seen
/// from their prefixes, passes a union of them, and inlines methods of an object beside one that
/// call each other, each file compiled by us or by `scalac` 3.9.0 (#1660, #1665, #1666).
#[test]
fn bounds_of_opaque_types_of_libraries_fit_dotty_s() {
    fits_dotty("opaquebounds");
}

/// Runs use.scala against lib.scala, both of tests/jvm/tastylib/`dir`: ours against ours, dotty's
/// `dotty-use.jar` against ours and ours against dotty's `dotty-lib.jar`; each prints `use.check`, which
/// it gives.
fn fits_dotty(dir: &str) -> String {
    let fixture = root().join("tests/jvm/tastylib").join(dir);
    let expected = std::fs::read_to_string(fixture.join("use.check")).expect("the expected output");
    let assert_prints = |output: Option<String>| {
        if let Some(output) = output {
            assert_eq!(output, expected);
        }
    };

    assert_prints(lib_and_use_output(dir));
    let ours = root().join("tmp/jvm-test").join(dir).join("lib");
    assert_prints(run_use(&fixture.join("dotty-use.jar"), &ours));

    let out = root().join(format!("tmp/jvm-test/{dir}-dotty"));
    let _ = std::fs::remove_dir_all(&out);
    assert_prints(use_output(dir, &out, &fixture.join("dotty-lib.jar")));
    expected
}

/// Classes of tests/jvm/tastylib/contextforms/use.scala inherit methods of lib.scala whose context
/// function result is a match type's, dependent or of `Unit`, and export `throws` methods. dotty
/// prints the same without `matched`, which crashes it (`integrateContextResults`).
#[test]
fn context_results_of_other_forms_are_parameters() {
    if let Some(out) = lib_and_use_output("contextforms") {
        assert_eq!(
            out,
            "(7,7)\nfailed\n(4,a)\n\
             public abstract void Accessing.Accessing$$super$unit(int,int)\n\
             public default scala.collection.immutable.List<java.lang.String> \
             Forms.dependent(int,java.lang.String)\n\
             public default void Accessing.unit(int,int)\n\
             public default void Forms.unit(int,int)\n"
        );
    }
}

/// The classes of tests/jvm/tastylib/contextinherit/clash.scala, with a method of the erased
/// signature a method of lib.scala with a context function result has in its class file, are refused
/// against dotty's library and with lib.scala in one run, also of two processes (#1570).
#[test]
fn clashes_with_context_results_of_libraries_are_refused() {
    let fixture = "tests/jvm/tastylib/contextinherit";
    let (clash, lib) = (format!("{fixture}/clash.scala"), format!("{fixture}/lib.scala"));
    let jar = format!("{fixture}/dotty-lib.jar");
    let runs: [&[&str]; 3] = [&["--cp", &jar], &[&lib], &["--processes", "2", &lib]];
    for args in runs {
        let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
            .current_dir(root())
            .args(["-d", "tmp/jvm-test/contextinherit-clash"])
            .args(args)
            .arg(&clash)
            .output()
            .expect("running scivolo-jvm");
        let errors = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success(), "{args:?}");
        for error in
            ["clash.scala:5:6: Name clash between defined", "clash.scala:8:6: Name clash between inherited"]
        {
            assert!(errors.contains(error), "{args:?}: {errors}");
        }
    }
}

/// A higher-kinded type member of tests/jvm/tastylib/prefixmembers/lib.scala that a subclass
/// bounds anew, read from its TASTy, has both bounds through a prefix of the subclass.
#[test]
fn overriding_higher_kinded_bounds_meet_from_tasty() {
    if let Some(out) = lib_and_use_output("prefixmembers") {
        assert_eq!(out, "Hole(1)\n");
    }
}

/// The overloads of tests/jvm/tastylib/hkoverloads/lib.scala, read from its TASTy, keep the
/// higher-kinded bound of a type parameter, so a `List` applies only to the one taking `C[E]`:
/// dotty prints the same.
#[test]
fn higher_kinded_bounds_read_from_tasty_select_overloads() {
    if let Some(out) = lib_and_use_output("hkoverloads") {
        assert_eq!(out, "seq\nmap\nstring\n");
    }
}

/// The type lambda bound `F2[x] >: F[x]` of tests/jvm/tastylib/hklambdabounds/lib.scala, read
/// from its TASTy, is inferred for `F2` and conforms to `F` (#539): dotty prints the same.
#[test]
fn type_lambda_bounds_read_from_tasty_conform_to_their_constructor() {
    if let Some(out) = lib_and_use_output("hklambdabounds") {
        assert_eq!(out, "List(1, 2, 3)\n");
    }
}

/// The type lambda bound `M[K, V] <: Map[K, V]` of `keyMapW` of
/// tests/jvm/tastylib/hkboundnames/lib.scala, read from its TASTy, keeps its own `K` and `V`
/// apart from the method's, so the implicit search picks `keyMapW` (#892): dotty prints the same.
#[test]
fn type_lambda_params_read_from_tasty_are_not_captured_by_name() {
    if let Some(out) = lib_and_use_output("hkboundnames") {
        assert_eq!(out, "{\"1\":\"one\"}\n{\"2\":\"two\"}\n{\"3\":\"three\"}\nList(4)\n");
    }
}

/// The refinement `{ type F[K] = List[K] }` of a parameter of tests/jvm/tastylib/hkrefinement/lib.scala,
/// read from its TASTy, is pickled in the caller's TASTy with the structural variances dotty gives a
/// type lambda tree over an alias (#899): dotty prints the same. The inferred type
/// `{ type G[X] <: Seq[X] }` of `Use.w` is pickled as dotty's: bounds over a type lambda with its
/// declared variance, not a type lambda over bounds.
#[test]
fn alias_type_lambdas_read_from_tasty_are_pickled() {
    use tasty::tags::{REFINEDtype, STABLE, TYPEBOUNDS, TYPELAMBDAtype};
    if let Some(out) = lib_and_use_output("hkrefinement") {
        assert_eq!(out, "7\n");
    }
    let bytes = std::fs::read(root().join("tmp/jvm-test/hkrefinement/use/Use.tasty")).expect("Use.tasty");
    let file = tasty::Tasty::parse(&bytes).expect("a TASTy file");
    let ast = tasty::Ast::parse(file.section("ASTs").expect("ASTs").bytes).expect("trees");
    let infos: Vec<_> = (ast.nodes())
        .filter(|&(id, _)| ast.tag(id) == REFINEDtype)
        .filter_map(|(id, _)| ast.kids(id).last().map(|&k| ast.deref(k)))
        .collect();
    assert!(infos.iter().all(|&i| ast.tag(i) != TYPELAMBDAtype), "a refinement's info is a type lambda");
    let invariant = |&i: &tasty::NodeId| {
        let kids = ast.kids(i);
        ast.tag(i) == TYPEBOUNDS && kids.last().is_some_and(|&k| ast.tag(k) == STABLE)
    };
    assert!(infos.iter().any(invariant), "no bounds of `G` with its variance");
}

/// The classes of tests/jvm/tastylib/hkoverride/use.scala implement the methods with
/// higher-kinded type parameters bounded by type lambdas of its lib.scala, read from its TASTy,
/// as their erased signatures agree: dotty prints the same.
#[test]
fn methods_with_bounded_higher_kinded_params_read_from_tasty_are_implemented() {
    if let Some(out) = lib_and_use_output("hkoverride") {
        assert_eq!(out, "1\n2\n3\n");
    }
}

/// Assignments to abstract `var`s of tests/jvm/tastylib/abstractvars/lib.scala, read from its
/// TASTy, call their setters: dotty prints the same (#426).
#[test]
fn abstract_vars_read_from_tasty_assign_through_setters() {
    if let Some(out) = lib_and_use_output("abstractvars") {
        assert_eq!(out, "direct\nlambda\n2\nL t!\n");
    }
}

/// A call of the export forwarder of tests/jvm/tastylib/exportforwarders/lib.scala, read from its
/// TASTy, names the forwarder's own erased result type, the alias the exporting object fixes,
/// against our library and against dotty's (`dotty-lib.jar`, from `scala-cli --power package
/// --library -S 3.9.0` of lib.scala): dotty prints the same (#429).
#[test]
fn export_forwarders_read_from_tasty_erase_their_own_type() {
    if let Some(out) = lib_and_use_output("exportforwarders") {
        assert_eq!(out, "TextTag\n");
    }
    let out = root().join("tmp/jvm-test/exportforwarders-dotty");
    let _ = std::fs::remove_dir_all(&out);
    let lib = root().join("tests/jvm/tastylib/exportforwarders/dotty-lib.jar");
    if let Some(output) = use_output("exportforwarders", &out, &lib) {
        assert_eq!(output, "TextTag\n");
    }
}

/// A `val` typed by an inline call on a prefix that is not stable, `query[Int]("a").mapTo[Req]` of
/// tests/jvm/tastylib/mapto/lib.scala read from its TASTy, whose result type is a type member of
/// the self type, gets the member as seen from the prefix's type, against our library and
/// against dotty's (`dotty-lib.jar`, from `scala-cli --power package --library -S 3.9.0` of
/// lib.scala): dotty prints the same (#593).
#[test]
fn inline_results_on_unstable_prefixes_read_from_tasty() {
    if let Some(out) = lib_and_use_output("mapto") {
        assert_eq!(out, "?a\n");
    }
    let out = root().join("tmp/jvm-test/mapto-dotty");
    let _ = std::fs::remove_dir_all(&out);
    let lib = root().join("tests/jvm/tastylib/mapto/dotty-lib.jar");
    if let Some(output) = use_output("mapto", &out, &lib) {
        assert_eq!(output, "?a\n");
    }
}

/// A `summonFrom` with a wildcard case in an inline method of tests/jvm/tastylib/summonfrom/lib.scala,
/// read from its TASTy, refers to `scala.implicit` and expands to either case: dotty prints the same.
#[test]
fn summon_from_bodies_read_from_tasty() {
    if let Some(out) = lib_and_use_output("summonfrom") {
        assert_eq!(out, "Int(1)\ns\n");
    }
}

/// The types of tests/jvm/tastylib/mappedannotationlib/lib.scala whose annotations have arguments
/// that refer to parameters, type parameters or `this`, inferred and read from its TASTy with the
/// arguments mapped (#933): dotty prints the same for use.scala against our library.
#[test]
fn annotation_arguments_are_mapped_with_their_types() {
    if let Some(out) = lib_and_use_output("mappedannotationlib") {
        let expected =
            "3\n(b,1,List(c),List(x),List(d),List(1),2)\n(cm,4,4,s,1,1.5)\n(1,5,3,List(7))\n(l,l,2,3,4)\n";
        assert_eq!(out, expected);
    }
}

/// A type inferred from a library's annotated type is refused where the annotation has a lambda,
/// which is not read.
#[test]
fn a_library_annotation_with_a_lambda_is_refused() {
    let out = root().join("tmp/jvm-test/lambdaannotation");
    let _ = std::fs::remove_dir_all(&out);
    let lib = out.join("lib");
    compile_fixture("mappedannotationlib", &lib, &[], "lib");
    let source = out.join("Lambda.scala");
    std::fs::write(&source, "object Lambda { val c = M.clos(2) }").expect("writing");
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .args(["--cp".as_ref(), lib.as_os_str(), "-d".as_ref(), out.as_os_str(), source.as_os_str()])
        .output()
        .expect("running scivolo-jvm");
    let stderr = String::from_utf8_lossy(&run.stderr);
    let refused = stderr.contains("a library type annotation with an argument of another kind");
    assert!(!run.status.success() && refused, "{stderr}");
    assert!(!out.join("Lambda.tasty").exists());
}

/// An enum extending `java.lang.Enum` of tests/jvm/tastylib/javaenum/lib.scala, read from its
/// TASTy, has its values, `valueOf` and `compareTo`: use.scala prints what dotty prints (use.check).
#[test]
fn java_enums_read_from_tasty() {
    if let Some(out) = lib_and_use_output("javaenum") {
        let check = std::fs::read_to_string(root().join("tests/jvm/tastylib/javaenum/use.check"));
        assert_eq!(out, check.expect("use.check"));
    }
}

/// The mixin forwarders and fields `Mixed` of tests/jvm/tastylib/mixinannotations/use.scala gets
/// from a trait read from TASTy keep the Java annotations of its members and their parameters,
/// split between getter, setter and field by meta-annotation, against our library and against
/// dotty's (`dotty-lib.jar`, from `scala-cli --power package --library -S 3.9.0` of lib.scala):
/// dotty prints the same (use.check).
#[test]
fn mixin_forwarders_keep_java_annotations_read_from_tasty() {
    let check = std::fs::read_to_string(root().join("tests/jvm/tastylib/mixinannotations/use.check"));
    let check = check.expect("use.check");
    if let Some(out) = lib_and_use_output("mixinannotations") {
        assert_eq!(out, check);
    }
    let out = root().join("tmp/jvm-test/mixinannotations-dotty");
    let _ = std::fs::remove_dir_all(&out);
    let lib = root().join("tests/jvm/tastylib/mixinannotations/dotty-lib.jar");
    if let Some(output) = use_output("mixinannotations", &out, &lib) {
        assert_eq!(output, check);
    }
}

/// Compiles tests/jvm/tastylib/`user`.scala against tests/jvm/tastylib/`jar`.jar into
/// tmp/jvm-test/`user`; the output of `main` on `java -Xverify:all`, `None` without java.
fn jar_user_output(jar: &str, user: &str, main: &str) -> Option<String> {
    let out = root().join("tmp/jvm-test").join(user);
    let _ = std::fs::remove_dir_all(&out);
    let lib = root().join(format!("tests/jvm/tastylib/{jar}.jar"));
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .arg("--cp")
        .arg(&lib)
        .arg("-d")
        .arg(&out)
        .arg(format!("tests/jvm/tastylib/{user}.scala"))
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return None;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", out.display(), lib.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// Inline methods of tests/jvm/tastylib/javaboundlib.jar, dotty's classes of javaboundlib/ and
/// javac's, select Java methods bounded by `Cloneable & Serializable`, signed with Java's erasure
/// `Cloneable`: javabounds.scala inlines them.
#[test]
fn java_methods_with_intersection_bounds_are_selected_by_java_s_signature() {
    if let Some(out) = jar_user_output("javaboundlib", "javabounds", "JavaBounds") {
        assert_eq!(out, "foo2\ntrue\n");
    }
}

/// The `Fields` of the `Selectable` classes of tests/jvm/tastylib/selectablelib.jar, dotty's
/// classes of selectablelib/, give tests/jvm/tastylib/selectablefields.scala typed field
/// selections: `NamedTuple.From` of a case class, also under `NamedTuple.Map` with match types.
#[test]
fn selectable_fields_read_from_tasty() {
    if let Some(out) = jar_user_output("selectablelib", "selectablefields", "SelectableFields") {
        assert_eq!(out, "a\nrow.id row.label\n");
    }
}

/// The implicits of tests/jvm/tastylib/paramconcat.jar, dotty's classes of paramconcat/, results
/// of an alias of a refinement in layers of low-priority traits, rank as when compiled from
/// source: tests/jvm/tastylib/paramconcats.scala summons the most specific, as dotty does.
#[test]
fn implicits_ranked_through_aliases_read_from_tasty() {
    if let Some(out) = jar_user_output("paramconcat", "paramconcats", "ParamConcats") {
        assert_eq!(out, "unitUnit\n");
    }
}

/// The macro of tests/jvm/tastylib/reflectaliaslib.jar, dotty's classes of reflectaliaslib/, sees
/// `scala.List` as an alias with the declarations of its class, and `Option`'s with the constructor
/// companion of `WithFilter`, the one `companionModule` of the class gives: reflectaliases.scala
/// prints what dotty prints.
#[test]
fn quotes_declarations_of_aliases_and_constructor_companions() {
    if let Some(out) = jar_user_output("reflectaliaslib", "reflectaliases", "ReflectAliases") {
        let list = "scala.package$.List alias=true declaredTypes=A declaredFields= listed=true\n";
        let option = "scala.Option alias=false declaredTypes=A,WithFilter,WithFilter$ \
                      declaredFields=WithFilter listed=true\n";
        assert_eq!(out, format!("{list}{option}"));
    }
}

/// An inline method of tests/jvm/tastylib/pkgaccessorlib.jar, dotty's classes of pkgaccessorlib/,
/// reaches a package-private object through dotty's accessor `inline$Hidden$i1(x: inner.type)`,
/// whose signature erases the package type to the package class: pkgaccessors.scala inlines it.
#[test]
fn package_typed_accessors_match_dotty_s_signature() {
    if let Some(out) = jar_user_output("pkgaccessorlib", "pkgaccessors", "PkgAccessors") {
        assert_eq!(out, "1\n");
    }
}

/// An inline method of a trait of tests/jvm/tastylib/defaultaccessorlib.jar, dotty's classes of
/// defaultaccessorlib/, reaches a protected inline method's default through dotty's accessor
/// `defaultaccessorlib$Base$$inline$step$default$1`: defaultaccessors.scala inlines it.
#[test]
fn accessors_of_default_getters_have_dotty_s_names() {
    if let Some(out) = jar_user_output("defaultaccessorlib", "defaultaccessors", "DefaultAccessors") {
        assert_eq!(out, "42\n");
    }
}

/// The TASTy of the programs tests/jvm/annotationtrees, whose annotated types keep the arguments
/// of their own annotation in pattern definitions, inlined ones too, and in another file, and
/// tests/jvm/refinementvariances, whose refinements declare the variances of new members, and
/// tests/jvm/refinedunrelated, whose refinements give members unrelated types, means the same as
/// dotty's in their `tasty` directories (ADR 0153).
#[test]
fn annotation_trees_and_refinement_variances_mean_dotty_s() {
    for (name, files) in [
        ("annotationtrees", &["annotationtrees", "otherfile"][..]),
        ("refinementvariances", &["refinementvariances"]),
        ("refinedunrelated", &["refinedunrelated"]),
    ] {
        let out = root().join("tmp/jvm-test/meaning").join(name);
        let _ = std::fs::remove_dir_all(&out);
        let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
            .current_dir(root())
            .arg("-d")
            .arg(&out)
            .args(files.iter().map(|f| format!("tests/jvm/{name}/{f}.scala")))
            .output()
            .expect("running scivolo-jvm");
        assert!(run.status.success(), "{name}: {}", String::from_utf8_lossy(&run.stderr));
        let compared = Command::new("python3")
            .current_dir(root())
            .args(["scripts/jvm-tasty.py", &format!("tests/jvm/{name}/tasty")])
            .arg(&out)
            .output()
            .expect("running python3");
        assert!(compared.status.success(), "{name}: {}", String::from_utf8_lossy(&compared.stdout));
    }
}

/// The call of a transparent inline macro of tests/jvm/tastylib/macrolib.jar, dotty's classes of
/// macrolib/, pickles as dotty's in tests/jvm/tastylib/macrocalls.scala: its trace selects the
/// macro's class from its package, and the trees the macro makes lie in the caller's source.
#[test]
fn library_macro_calls_pickle_as_dotty_s() {
    let out = root().join("tmp/jvm-test/macrocalls");
    let _ = std::fs::remove_dir_all(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .args(["--cp", "tests/jvm/tastylib/macrolib.jar", "-d"])
        .arg(&out)
        .arg("tests/jvm/tastylib/macrocalls.scala")
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let ours = std::fs::read(out.join("th/Use.tasty")).expect("our TASTy");
    let theirs = std::fs::read(root().join("tests/jvm/tastylib/macrocalls-Use.tasty")).expect("dotty's");
    assert!(trees_and_flags(&ours) == trees_and_flags(&theirs), "Use.tasty differs from dotty's");
}

/// scala-cli 3.9.0 compiles tests/jvm/tastylib/user.scala against the jar, and the result runs
/// on `java -Xverify:all`, when both are on the PATH.
#[test]
fn scala_cli_compiles_against_the_jar() {
    let missing = |tool: &str| Command::new(tool).arg("--version").output().is_err();
    if missing("scala-cli") || missing("java") {
        eprintln!("no scala-cli or java on the PATH: skipped");
        return;
    }
    let jar = geo_jar("tastylib-scala-cli");
    let dir = jar.parent().expect("a directory").to_owned();
    let compiled = Command::new("scala-cli")
        .args(["--power", "compile", "-S", "3.9.0", "--server=false", "--quiet", "--workspace"])
        .arg(dir.join("ws"))
        .arg("-d")
        .arg(dir.join("user"))
        .arg("--jar")
        .arg(&jar)
        .arg(root().join("tests/jvm/tastylib/user.scala"))
        .output()
        .expect("running scala-cli");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", dir.join("user").display(), jar.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "User"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(root().join("tests/jvm/tastylib/user.check")).expect("user.check");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}
