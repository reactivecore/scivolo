//! The SemanticDB names of the symbols of a typed program, against those of dotty 3.9.0's
//! `-Xsemanticdb` file of `tests/semanticdb/Symbols.scala`, read with metap.

mod snippet;

use snippet::type_text;
use std::collections::BTreeSet;
use syntax::names::Names;
use tasty::{SymbolId, Universe};
use testprograms::{libs_dir, present};
use typer::semanticdb::{SymbolNames, is_global};
use typer::tpd::{TNodeId, Tpd, Tree};

/// The program, the file dotty compiled.
const PROGRAM: &str = include_str!("../../../tests/semanticdb/Symbols.scala");

/// Opens the library as scivolo-jvm does: Scala's library and the JDK from their class files.
fn jvm_universe() -> Option<Universe> {
    let jars = present(typer::dump::jvm_jars(&libs_dir()))?;
    let mut u = Universe::open(&jars).expect("the library");
    u.set_jdk(classfile::Jdk::default());
    u.use_java_classfiles(&[0]).expect("the library's class files");
    Some(u)
}

/// The trees under `root`, it first.
fn trees(tpd: &Tpd, root: TNodeId) -> Vec<TNodeId> {
    tpd.fold(Vec::new(), root, &mut |mut out, t| {
        out.push(t);
        out
    })
}

/// The name of a value, method or type definition.
fn def_name(tpd: &Tpd, names: &Names, t: TNodeId) -> Option<String> {
    match *tpd.tree(t) {
        Tree::ValDef { name, .. } | Tree::DefDef { name, .. } | Tree::TypeDef { name, .. } => {
            Some(names.text(name.name).to_owned())
        }
        _ => None,
    }
}

/// The SemanticDB names of the symbols the trees under `root` define or refer to.
fn symbol_names(u: &mut Universe, tpd: &Tpd, root: TNodeId) -> BTreeSet<String> {
    let symbols: Vec<SymbolId> = trees(tpd, root).into_iter().filter_map(|t| tpd.sym(t)).collect();
    let global: Vec<SymbolId> = symbols.into_iter().filter(|&s| is_global(u, s)).collect();
    global.into_iter().map(|s| SymbolNames::default().name(u, s, None)).collect()
}

#[test]
fn definitions_and_references_have_dotty_s_names() {
    let Some(mut u) = jvm_universe() else { return };
    let mut names = Names::default();
    let typed = type_text(&mut u, &mut names, PROGRAM, &[]).unwrap_or_else(|e| panic!("{e}"));
    let (tpd, root) = (&typed.tpd, typed.root);

    let defined = symbol_names(&mut u, tpd, root);
    let missing: Vec<&str> = DEFINED.iter().filter(|d| !defined.contains(**d)).copied().collect();
    assert!(missing.is_empty(), "missing {missing:?} among {defined:#?}");

    let mut wrong = Vec::new();
    for t in trees(tpd, root) {
        let Some((val, expected)) =
            def_name(tpd, &names, t).and_then(|n| REFERENCED.iter().find(|r| r.0 == n))
        else {
            continue;
        };
        let Tree::ValDef { rhs: Some(rhs), .. } = *tpd.tree(t) else { continue };
        let found = symbol_names(&mut u, tpd, rhs);
        if !found.contains(*expected) {
            wrong.push(format!("{val}: {expected} not among {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn locals_are_numbered_in_the_order_they_are_first_named() {
    let Some(mut u) = jvm_universe() else { return };
    let mut names = Names::default();
    let typed = type_text(&mut u, &mut names, PROGRAM, &[]).unwrap_or_else(|e| panic!("{e}"));
    let defs: Vec<(String, SymbolId)> = trees(&typed.tpd, typed.root)
        .into_iter()
        .filter_map(|t| Some((def_name(&typed.tpd, &names, t)?, typed.tpd.sym(t)?)))
        .collect();
    let def = |n: &str| defs.iter().rfind(|d| d.0 == n).unwrap_or_else(|| panic!("no {n}")).1;
    let [a, g, y] = ["a", "g", "y"].map(def);
    for s in [a, g, y] {
        let owner = u.symbol(s).owner.map(|o| (u.symbol(o).name.clone(), u.symbol(o).kind));
        assert!(!is_global(&u, s), "{} owned by {owner:?}", u.symbol(s).name);
    }

    let mut sdb = SymbolNames::default();
    assert_eq!(sdb.name(&mut u, a, Some(10)), "local0");
    assert_eq!(sdb.name(&mut u, g, Some(20)), "local1");
    assert_eq!(sdb.name(&mut u, a, Some(10)), "local0");
    assert_eq!(sdb.param_name(&mut u, g, "y"), "<?>");
    assert_eq!(sdb.name(&mut u, y, Some(30)), "local2");
    assert_eq!(sdb.param_name(&mut u, g, "y"), "local2");
    assert_eq!(sdb.fresh_local(), "local3");
    let top = def("top");
    assert_eq!(sdb.param_name(&mut u, top, "x"), "sdb2/snippet$package.top().(x)");
}

/// Global definitions with dotty's names; the file is `snippet.scala` here.
const DEFINED: &[&str] = &[
    "sdb2/C#",
    "sdb2/C#A#",
    "sdb2/C#O.",
    "sdb2/C#[T]",
    "sdb2/C#`<init>`().",
    "sdb2/C#`<init>`().(p)",
    "sdb2/C#`<init>`().(q)",
    "sdb2/C#`<init>`(+1).",
    "sdb2/C#`<init>`(+1).(p)",
    "sdb2/C#`odd name`().",
    "sdb2/C#f().",
    "sdb2/C#f(+1).",
    "sdb2/C#f(+2).",
    "sdb2/C#f(+2).(y)",
    "sdb2/C#f(+2).[U]",
    "sdb2/C#p.",
    "sdb2/C#q().",
    "sdb2/C#v().",
    "sdb2/C#v(+1).",
    "sdb2/C#w.",
    "sdb2/C.",
    "sdb2/C.f().",
    "sdb2/Calls.",
    "sdb2/Calls.loc.",
    "sdb2/K#",
    "sdb2/K#`<init>`().",
    "sdb2/K#a.",
    "sdb2/K.",
    "sdb2/snippet$package.",
    "sdb2/snippet$package.top().",
    "sdb2/snippet$package.top().(x)",
];

/// Values of `Calls` and dotty's name of a symbol their right-hand side refers to.
const REFERENCED: &[(&str, &str)] = &[
    ("f0", "sdb2/C#f()."),
    ("f1", "sdb2/C#f(+1)."),
    ("f2", "sdb2/C#f(+2)."),
    ("f3", "sdb2/C#v(+1)."),
    ("f4", "sdb2/C#v()."),
    ("f5", "sdb2/C#`odd name`()."),
    ("f6", "sdb2/C.f()."),
    ("i1", "scala/Int#`+`(+4)."),
    ("i2", "scala/Int#`+`(+5)."),
    ("i3", "scala/Int#`+`(+7)."),
    ("i4", "scala/Int#`+`()."),
    ("i5", "scala/Int#toLong()."),
    ("s1", "java/lang/String#substring()."),
    ("s2", "java/lang/String#substring(+1)."),
    ("s3", "java/lang/String#indexOf(+4)."),
    ("m1", "java/lang/Math#max()."),
    ("m2", "java/lang/Math#max(+1)."),
    ("m3", "java/lang/Integer#MAX_VALUE."),
    ("m4", "java/lang/Integer#toString(+1)."),
    ("m5", "java/lang/Integer#valueOf(+1)."),
    ("sb", "java/lang/StringBuilder#append(+9)."),
    ("b1", "scala/util/boundary.break()."),
    ("k", "sdb2/K#copy()."),
    ("bx", "scala/runtime/BoxesRunTime#boxToInteger()."),
    ("st", "scala/runtime/Statics#mix()."),
    ("pr", "scala/Predef.println(+1)."),
    ("tp", "scala/Tuple2#_1."),
    ("ls", "scala/collection/LinearSeqOps#foldLeft()."),
    ("t", "sdb2/snippet$package.top()."),
    ("o", "sdb2/C#O."),
];
