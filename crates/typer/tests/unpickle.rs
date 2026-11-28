//! Reading the bodies of the library's inline methods: overloads selected by signature, and the
//! bodies refused with the kind of their first construct outside the subset.

use std::path::Path;
use syntax::names::Names;
use tasty::{Kind, SymbolId, Universe};
use typer::dump::library_jars;
use typer::tpd::Tpd;
use typer::tpd::print::Printer;

fn universe() -> Option<Universe> {
    let jars = library_jars(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return None;
    }
    Some(Universe::open(&jars).expect("the library"))
}

/// The inline methods named `name` of class `class`, of package `pkg`.
fn inline_defs(u: &mut Universe, pkg: &str, class: &str, name: &str) -> Vec<SymbolId> {
    let p = u.package(pkg).expect("a package");
    let c = u.decl(p, class).unwrap().into_iter().find(|&c| u.symbol(c).kind == Kind::Class).unwrap();
    let defs = u.decl(c, name).unwrap();
    defs.into_iter().filter(|&d| u.symbol(d).flags.has(tasty::tags::INLINE)).collect()
}

/// The body of `meth` printed, or why it is refused.
fn read(u: &mut Universe, meth: SymbolId) -> Result<String, &'static str> {
    let (mut tpd, mut names) = (Tpd::default(), Names::default());
    let def = typer::unpickle::inline_def(u, &mut tpd, &mut names, meth)?;
    let mut p = Printer { tpd: &tpd, names: &names, u, out: String::new(), source_len: 0 };
    p.tree(def);
    Ok(p.out)
}

#[test]
fn overloads_are_selected_by_signature() {
    let Some(mut u) = universe() else { return };
    let asserts = inline_defs(&mut u, "scala", "Predef$", "assert");
    assert_eq!(asserts.len(), 2);
    let bodies: Vec<String> = asserts.into_iter().map(|a| read(&mut u, a).unwrap()).collect();
    assert!(bodies.iter().any(|b| b.contains("assertFailed#()")));
    assert!(bodies.iter().any(|b| b.contains("assertFailed#(java.lang.Object)")));
}

#[test]
fn local_methods_and_closures_are_read_with_their_symbols() {
    let Some(mut u) = universe() else { return };
    let defs = inline_defs(&mut u, "scala.scalanative.runtime", "Continuations$", "boundary");
    assert!(!defs.is_empty());
    for d in defs {
        let body = read(&mut u, d).unwrap();
        assert!(body.contains("(Closure"), "{body}");
        assert!(
            body.contains("(DefDef 1..1@1 sym=\"scala.scalanative.runtime.Continuations$._$$anonfun"),
            "{body}"
        );
    }
}

#[test]
fn polymorphic_function_parameters_are_read() {
    let Some(mut u) = universe() else { return };
    let defs = inline_defs(&mut u, "scala", "Tuple", "map");
    assert!(!defs.is_empty());
    for d in defs {
        assert!(read(&mut u, d).is_ok());
    }
}

/// The library with `tests/macros/lib/macros.jar`, and the index of the latter.
fn with_macros() -> Option<(Universe, usize)> {
    with_jar("tests/macros/lib/macros.jar")
}

/// The library with jar `jar`, a path from the repository root, and the index of the latter.
fn with_jar(jar: &str) -> Option<(Universe, usize)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut jars = library_jars(&root.join("ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return None;
    }
    let index = jars.len();
    jars.push(root.join(jar));
    let mut u = Universe::open(&jars).expect("the library");
    u.use_java_classfiles(&[index]).expect("the jar's class files");
    Some((u, index))
}

/// The TASTy file `path` of the library read whole, printed, with its stubbed members.
fn read_file(u: &mut Universe, path: &str) -> Result<(String, Vec<String>), &'static str> {
    let file = u.load_file(path).expect("a readable file").expect("a file of the library");
    let (mut tpd, mut names) = (Tpd::default(), Names::default());
    let read = typer::unpickle::top_level(u, &mut tpd, &mut names, file)?;
    let stubbed = read.stubbed.iter().map(|s| format!("{}: {}", u.full_name(s.member), s.reason)).collect();
    let mut p = Printer { tpd: &tpd, names: &names, u, out: String::new(), source_len: 0 };
    p.tree(read.tree);
    Ok((p.out, stubbed))
}

/// The members of the fixture whose bodies are not read, with the reason.
const STUBBED: &[&str] =
    &["macrolib.Retained.greet$retainedBody: an inlined call of another kind than a call trace"];

#[test]
fn every_tasty_file_of_the_macro_fixture_is_read() {
    let Some((mut u, index)) = with_macros() else { return };
    let paths = u.tasty_paths(index);
    assert!(paths.len() > 20, "{paths:?}");
    let mut stubbed = Vec::new();
    for path in paths {
        let (_, stubs) = read_file(&mut u, &path).unwrap_or_else(|r| panic!("{path}: {r}"));
        stubbed.extend(stubs);
    }
    assert_eq!(stubbed, STUBBED);
}

#[test]
fn package_clauses_classes_objects_and_templates_are_read() {
    let Some((mut u, _)) = with_macros() else { return };
    let (tree, stubs) = read_file(&mut u, "macrolib/Shown.tasty").unwrap();
    assert!(stubs.is_empty());
    for part in ["(PackageDef", "sym=\"macrolib\"", "(Import", "sym=\"macrolib.Shown\"", "(Template"] {
        assert!(tree.contains(part), "{part} in {tree}");
    }
    assert!(tree.contains("(DefDef 24369..24437@24382 sym=\"macrolib.Shown$.auto"), "{tree}");
    assert!(tree.contains("(ValDef 24353..24353 sym=\"macrolib.Shown\" [OBJECT]"), "{tree}");
}

#[test]
fn quote_and_splice_patterns_are_read() {
    let Some((mut u, _)) = with_macros() else { return };
    let (tree, stubs) = read_file(&mut u, "macrolib/TypePatterns.tasty").unwrap();
    assert!(stubs.is_empty(), "{stubs:?}");
    assert!(tree.contains("(QuotePattern"), "{tree}");
    let (tree, _) = read_file(&mut u, "macrolib/Macros.tasty").unwrap();
    assert!(tree.contains("(SplicePattern"), "{tree}");
}

#[test]
fn a_static_object_referred_to_in_its_own_body_is_an_identifier() {
    let Some((mut u, _)) = with_jar("crates/typer/tests/inlined/lib/lib.jar") else { return };
    let (tree, _) = read_file(&mut u, "inl/SelfRef.tasty").unwrap();
    assert!(tree.contains("(Ident 3586..3593@3586 sym=\"inl.SelfRef\""), "{tree}");
    assert!(!tree.contains("sym=\"inl.SelfRef$\" :T:inl.SelfRef$ (This"), "{tree}");
}

#[test]
fn a_captured_type_argument_is_read() {
    let Some((mut u, _)) = with_macros() else { return };
    let (tree, stubs) = read_file(&mut u, "macrolib/Terms.tasty").unwrap();
    assert!(stubs.is_empty(), "{stubs:?}");
    assert!(tree.contains("sym=\"macrolib.Terms$.exprMatchImpl"), "{tree}");
    assert!(!tree.contains("java.lang.InternalError"), "{tree}");
}

#[test]
fn a_pattern_type_variable_is_owned_by_its_closest_enclosing_definition() {
    let Some((mut u, _)) = with_jar("tests/macros/lib/legacy33.jar") else { return };
    let (tree, stubs) = read_file(&mut u, "legacy/Helper.tasty").unwrap();
    assert!(stubs.is_empty(), "{stubs:?}");
    assert!(tree.contains("sym=\"legacy.Helper._$_$_$s\""), "{tree}");
}

#[test]
fn a_member_of_both_sides_of_an_intersection_is_the_one_its_base_classes_list_first() {
    let Some((mut u, _)) = with_jar("tests/macros/lib/legacy33.jar") else { return };
    let (tree, stubs) = read_file(&mut u, "legacy/Legacy.tasty").unwrap();
    assert!(stubs.is_empty(), "{stubs:?}");
    assert!(tree.contains("sym=\"legacy.Shown.name#()\""), "{tree}");
    assert!(!tree.contains("sym=\"legacy.Named.name#()\""), "{tree}");
}

#[test]
fn pattern_type_variables_of_closures_are_owned_by_the_innermost_closure() {
    let Some((mut u, _)) = with_jar("tests/macros/lib/legacy33.jar") else { return };
    let (tree, stubs) = read_file(&mut u, "legacy/Owners.tasty").unwrap();
    assert!(stubs.is_empty(), "{stubs:?}");
    let count = |name: &str| tree.matches(&format!("sym=\"legacy.Owners$.{name}\"")).count();
    assert_eq!(count("_$_$_$t"), count("_$_$_$r") - count("_$_$_$u"), "{tree}");
    assert_eq!(count("_$_$_$_$_$t"), count("_$_$_$_$_$s"), "{tree}");
    assert_eq!(count("_$_$_$_$t"), count("_$_$_$_$r"), "{tree}");
    assert_eq!(count("_$t") + count("_$_$t"), 0, "{tree}");
}

#[test]
fn annotated_type_trees_are_read() {
    let Some(mut u) = universe() else { return };
    let defs = inline_defs(&mut u, "scala.util", "boundary$", "apply");
    assert!(!defs.is_empty());
    for d in defs {
        assert!(read(&mut u, d).is_ok());
    }
}
