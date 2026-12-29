//! What a quote refers to from the scope it is written in. Each directory of tests/jvm named here
//! is a program of `Mac.scala` if it has macros, other files they need, and `Use.scala` that calls
//! them; its `use.check` is the output of `scala-cli run -S 3.9.0` on the directory, but for
//! `quotedoverloads`, `opaquearrayspread` and `opaquepathselections` (`docs/upstream-bugs.md` 181,
//! 182 and 193).

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `files` into `out` with `classpath` as the class path.
fn compile(out: &Path, classpath: Option<&Path>, files: &[PathBuf]) {
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    scivolo.arg("--no-javac").arg("-d").arg(out);
    if let Some(dir) = classpath {
        scivolo.arg("--cp").arg(dir);
    }
    let run = scivolo.args(files).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{files:?}: {}", String::from_utf8_lossy(&run.stderr));
}

/// Checks that `Use` of tests/jvm/`program` prints the check, with its macros
/// compiled in the same run and before it.
fn prints_the_check(program: &str) {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let sources = root().join("tests/jvm").join(program);
    let entries = std::fs::read_dir(&sources).expect("the program").map(|e| e.expect("an entry").path());
    let mut files: Vec<PathBuf> = entries.filter(|p| p.extension().is_some_and(|e| e == "scala")).collect();
    files.sort();
    let (callers, macros): (Vec<PathBuf>, Vec<PathBuf>) =
        files.iter().cloned().partition(|f| f.ends_with("Use.scala"));
    let dir = root().join("tmp/jvm-test/quotedscopes").join(program);
    let _ = std::fs::remove_dir_all(&dir);
    let (one_run, lib, out) = (dir.join("one-run"), dir.join("lib"), dir.join("out"));

    compile(&one_run, None, &files);
    std::fs::create_dir_all(&lib).expect("a directory");
    if !macros.is_empty() {
        compile(&lib, None, &macros);
    }
    compile(&out, Some(&lib), &callers);

    let check = std::fs::read_to_string(sources.join("use.check")).expect("the check");
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    for dirs in [&[one_run][..], &[out, lib]] {
        let parts = dirs.iter().chain([&library]);
        let classpath = std::env::join_paths(parts).expect("a class path");
        let run = Command::new("java").args(["-Xverify:all", "-cp"]).arg(classpath).arg("Use").output();
        let run = run.expect("java");
        let (printed, errors) = (String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        assert_eq!(printed, check, "{dirs:?}: {errors}");
    }
}

/// Inside its scope an opaque type is its alias for `Type.of`, `Type.show`, quote patterns,
/// `TypeRepr` and quoted definitions: also applied, under type parameters, in a companion, in an
/// object of the object, at the top level of a package, in a class, in a trait, and in an inline
/// method of the scope called from outside it (#1367).
#[test]
fn quotes_see_the_alias_of_an_opaque_type_in_its_scope() {
    let programs = [
        "quotedopaque",
        "quotedopaqueparams",
        "quotedopaquetoplevel",
        "quotedopaqueclass",
        "quotedopaqueinline",
        "quotedopaquereflect",
        "quotedopaquenested",
        "quotedopaquemembers",
        "quotedopaquepatterns",
    ];
    programs.into_iter().for_each(prints_the_check);
}

/// Inside its scope an opaque type named by a path (`Ids.Id`, `p.Top`, `self.T`) is its alias for
/// macros too, and outside not: in patterns, `=:=`, `<:<`, the implicit searches of the macro and
/// the arguments, in nested objects, classes and lambdas, at the top level, in a companion, a
/// trait and a local object, and in an inline method of the scope expanded in it and outside
/// (#1393).
#[test]
fn macros_see_the_alias_of_an_opaque_type_named_by_path_in_its_scope() {
    ["quotedopaquepaths", "quotedopaquepathsplaces", "quotedopaquepathsvalues"]
        .into_iter()
        .for_each(prints_the_check);
}

/// The tag of a type a quote pattern refers to is found beside a given of another type, beside a
/// second tag, as the innermost given of the type, and beside a `using` clause of the enclosing
/// method (#1482).
#[test]
fn quote_patterns_find_the_tags_of_the_types_they_refer_to() {
    prints_the_check("quotedpatterntags");
}

/// The questions a macro asks about an opaque type see its alias in its scope, by its simple name
/// and through a `this`, and its upper bound through its path and outside (#1404).
#[test]
fn macro_questions_see_the_alias_of_an_opaque_type_in_its_scope() {
    prints_the_check("opaquetypequestions");
}

/// `classSymbol`, `typeSymbol` and `baseClasses` of intersections, unions, refinements, type
/// lambdas, singletons and match types, and the members of symbols of opaque types (#1404).
#[test]
fn macros_find_the_class_of_every_kind_of_type() {
    prints_the_check("macroclasssymbols");
}

/// The `typeRef` of the symbol of an opaque type refers to it through the `this` of its owner and is
/// its alias in every macro, called in its scope or outside, at the inlining or in the typer
/// (#1393).
#[test]
fn macros_see_the_alias_of_an_opaque_type_through_the_reference_of_its_symbol() {
    prints_the_check("quotedopaquethisrefs");
}

/// So is that of an opaque type read from TASTy, which stays opaque named directly, through
/// aliases, as a type argument and in the types of members (#1424).
#[test]
fn macros_see_the_alias_of_an_opaque_type_of_a_library_through_the_reference_of_its_symbol() {
    prints_the_check("quotedopaquelibrary");
}

/// A macro selects a member of the alias from an argument of such a type, where dotty reports the
/// member undefined (`docs/upstream-bugs.md` 193).
#[test]
fn macros_select_members_of_the_alias_of_an_opaque_type_named_by_path() {
    prints_the_check("opaquepathselections");
}

/// Inline matches and `summonFrom` see that alias as macros do (#1393).
#[test]
fn inline_matches_see_the_alias_of_an_opaque_type_named_by_path_in_its_scope() {
    prints_the_check("opaquepathinlines");
}

/// Outside its scope an opaque type stays opaque: no pattern of its alias matches it, and no
/// `TypeRepr` comparison equates them (#1367).
#[test]
fn quotes_outside_the_scope_of_an_opaque_type_do_not_see_its_alias() {
    prints_the_check("quotedopaqueoutside");
}

/// An argument of an inline method in the scope of an opaque type has the alias in its type, by
/// value and as an inline parameter; one of an inline method outside the scope has not (#1367).
#[test]
fn macro_arguments_show_the_alias_only_to_macros_in_the_scope() {
    prints_the_check("quotedopaquearguments");
}

/// A macro implementation calls inline methods with type quotes, expression quotes and quote
/// patterns of another object of its file and of another file (#1366).
#[test]
fn inline_methods_with_quotes_inline_into_macros_of_their_file_and_of_others() {
    ["quotedinlinehelpers", "quotedinlinehelpersfile", "quotedinlinepatterns"]
        .into_iter()
        .for_each(prints_the_check);
}

/// Quote patterns on type parameters of an inline method, called with applied types of the type
/// parameters of a macro, match and bind as patterns written with those types (#1394).
#[test]
fn quote_patterns_on_type_parameters_of_inline_methods_take_applied_types() {
    prints_the_check("quotedinlinepatterntypes");
}

/// Methods of a quoted class take and return other classes of the quote, in arrays, functions,
/// type parameters and constructors, with the quote nested in local definitions and the macro
/// called from another package's class (#1365).
#[test]
fn methods_of_quoted_classes_take_other_classes_of_the_quote() {
    prints_the_check("quotedclasses");
}

/// Overloads that differ in the class of the quote they take are told apart, where dotty reports
/// the method undefined (#1365).
#[test]
fn overloads_on_classes_of_the_quote_are_told_apart() {
    prints_the_check("quotedoverloads");
}

/// Overloads on two classes `Item` of the quote, one of them in a method of it, are refused: the
/// names in the signature of a call do not tell which one it takes (#1365).
#[test]
fn overloads_on_classes_of_one_name_in_the_quote_are_refused() {
    let dir = root().join("tmp/jvm-test/quotedscopes/samenames");
    std::fs::create_dir_all(&dir).expect("a directory");
    let program = r#"import scala.quoted.*
object M:
  inline def p: String = ${ pI }
  def pI(using Quotes): Expr[String] = '{
    class Item
    type Outer = Item
    def local: String =
      class Item extends Outer
      class Box { def add(i: Item): String = "inner"; def add(i: Outer): String = "outer" }
      new Box().add(new Item)
    local
  }
"#;
    let (mac, caller) = (dir.join("Mac.scala"), dir.join("Use.scala"));
    std::fs::write(&mac, program).expect("the macro");
    std::fs::write(&caller, "object Use { def main(a: Array[String]): Unit = println(M.p) }\n")
        .expect("its caller");
    let mut scivolo = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    let run = scivolo.arg("--no-javac").arg("-d").arg(dir.join("out")).args([mac, caller]).output();
    let run = run.expect("running scivolo-jvm");
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && errors.contains("overloaded on classes of one name"), "{errors}");
}

/// The arguments of a repeated parameter `xs: O*` of an inline method in the scope of opaque type
/// `O`, by value and inline, listed, spread and none, and an `inline if` on a constant beside
/// arguments of type `O` (#1367).
#[test]
fn repeated_arguments_of_opaque_types_are_cast_as_sequences() {
    prints_the_check("opaquevarargs");
}

/// Closures given to an inline method in the scope of an opaque type are inlined through the cast of
/// the argument: context, plain and polymorphic functions, with by-name parameters, ascribed, in a
/// block of pure bindings and from other inline methods (#1367).
#[test]
fn closures_with_opaque_types_are_inlined() {
    prints_the_check("opaqueclosures");
    for dir in ["one-run", "out"] {
        let class = root().join("tmp/jvm-test/quotedscopes/opaqueclosures").join(dir).join("Use$.class");
        let Ok(bytes) = std::fs::read(class) else { return };
        let text = String::from_utf8_lossy(&bytes);
        for method in [
            "context",
            "plain",
            "sum",
            "add",
            "poly",
            "byNameFunction",
            "typed",
            "inlined",
            "viaInline",
            "block",
        ] {
            assert!(!text.contains(&format!("{method}$$anonfun")), "a closure of {method} in {dir}");
        }
    }
}

/// An array spread into such a parameter is wrapped, where dotty's code fails with a
/// `ClassCastException` (`docs/upstream-bugs.md` 182).
#[test]
fn arrays_of_opaque_types_spread_into_inline_methods() {
    prints_the_check("opaquearrayspread");
}

/// Parameters of the singleton type of another parameter whose type a spliced type bounds or is
/// (#1368).
#[test]
fn methods_of_quoted_classes_take_singleton_types_of_their_parameters() {
    prints_the_check("quotedsingletons");
}

/// A type member of a value has the `Type` a given member of the value gives it, imported from it:
/// quoted directly, in an inline method expanded there, and as a parameter of the value's class,
/// also of a value whose class is applied to a wildcard or to a pattern's type variable (#1342).
#[test]
fn quotes_find_the_type_a_given_member_of_a_value_gives_its_type_member() {
    prints_the_check("pathtypetags");
}

/// The type of a transparent inline call that creates an instance of a class of an object with
/// opaque types names the class through the object, not through the proxy of the expansion: also
/// in functions, type arguments and objects nested in it, whose initialisers run (#1463).
#[test]
fn transparent_inline_methods_create_classes_of_objects_with_opaque_types() {
    prints_the_check("opaqueproxyclasses");
}
