//! Pickling quotes: typed trees pickled read back equal; dotty's quotes read and pickled again
//! give their bytes.

mod snippet;

use std::path::Path;
use syntax::ast::Span;
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::names::Names;
use syntax::parse::Parser;
use syntax::source::SourceFile;
use tasty::write::text_line_sizes;
use tasty::{Ast, Kind, SymbolId, Tasty, TastySpan, Universe, decode_positions, dump, line_sizes};
use typer::dump::library_jars;
use typer::pickle::{QuoteSource, pickle_positioned_quote, pickle_quote};
use typer::tpd::print::Printer;
use typer::tpd::{TNodeId, Tpd, Tree};
use typer::type_unit;
use typer::unpickle::{Unpickled, quote};

/// The library with the jars `extra` of the repository.
fn universe(extra: &[&str]) -> Option<Universe> {
    let mut jars = snippet::jars()?;
    jars.extend(extra.iter().map(|j| testprograms::repository().join(j)));
    Some(Universe::open(&testprograms::present(jars)?).expect("the library"))
}

/// The name table shown and the `ASTs` section of TASTy `bytes`.
fn parts(bytes: &[u8]) -> (Vec<String>, Vec<u8>) {
    let t = Tasty::parse(bytes).unwrap();
    let names = t.names.iter().map(|(r, _)| format!("{:?}", t.names.get(r))).collect();
    (names, t.section("ASTs").unwrap().bytes.to_vec())
}

/// The `ASTs` section of TASTy `bytes`, printed.
fn shown_ast(bytes: &[u8]) -> String {
    let t = Tasty::parse(bytes).unwrap();
    match Ast::parse(t.section("ASTs").unwrap().bytes) {
        Ok(ast) => dump(&ast, &t.names),
        Err(e) => format!("unparsed: {e:?}"),
    }
}

/// `printed` without the span after each tree's class name.
fn without_spans(printed: &str) -> String {
    let mut out = String::new();
    for (i, part) in printed.split('(').enumerate() {
        if i > 0 {
            out.push('(');
        }
        match part.split_once(' ').filter(|_| i > 0) {
            Some((class, rest)) => {
                out.push_str(class);
                out.push_str(rest.find([' ', ')']).map_or("", |at| &rest[at..]));
            }
            None => out.push_str(part),
        }
    }
    out
}

/// The right-hand sides of the vals named `vals` in unit `text`, typed.
fn typed_rhss(u: &mut Universe, text: &str, vals: &[&str]) -> (Tpd, Names, Vec<TNodeId>) {
    let source = SourceFile::new("t.scala", text);
    let mut names = Names::default();
    let mut p = Parser::new(&source, &mut names, Config::from_options(&[]));
    let root = p.parse();
    let cfg = p.s.cfg;
    let root = Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, &source, cfg).unit(root);
    let typed = type_unit(u, &mut p.ast, (p.s.names, &mut p.fresh), (root, cfg), None);
    let Ok(typed) = typed else { panic!("{text} untyped") };
    let mut rhss = Vec::new();
    let mut todo = vec![typed.root];
    while let Some(t) = todo.pop() {
        if let Tree::ValDef { name, rhs: Some(rhs), .. } = *typed.tpd.tree(t)
            && vals.contains(&names.text(name.name))
        {
            rhss.push(rhs);
        }
        todo.extend(typed.tpd.children(t).iter());
    }
    (typed.tpd, names, rhss)
}

#[test]
fn typed_expressions_read_back_equal() {
    let Some(mut u) = universe(&[]) else { return };
    let text = "object T {
        val a = if \"x\".length < 2 then 1 else Math.max(3, 4)
        val b = new java.lang.StringBuilder(\"y\").append(1.5f).toString
        val c = List[Long](1L, 'c'.toLong).apply(0)
        val d = while false do println('d')
        val e = (scala.Predef.identity[String](null): CharSequence)
        val f = { -1.0; Nil.isEmpty }
    }";
    let vals = ["a", "b", "c", "d", "e", "f"];
    let (mut tpd, mut names, rhss) = typed_rhss(&mut u, text, &vals);
    assert_eq!(rhss.len(), vals.len());
    for rhs in rhss {
        let bindings = tpd.list(&[]);
        let tree = Tree::Inlined { call: None, bindings, expansion: rhs };
        let root = tpd.node(tree, Span::NONE, tpd.get(rhs).tpe, None);
        let bytes = pickle_quote((&mut u, &tpd, &names), root, &[]).unwrap();
        let unit = u.root();
        let Ok(Unpickled::Quote(q)) = quote((&mut u, &mut tpd, &mut names), bytes, unit, &[]) else {
            panic!("unread");
        };
        let Tree::Inlined { expansion, .. } = *tpd.tree(q.root) else { panic!("not inlined") };
        let [ours, read] = [rhs, expansion].map(|t| {
            let mut p = Printer { tpd: &tpd, names: &names, u: &mut u, out: String::new(), source_len: 0 };
            p.tree(t);
            without_spans(&p.out)
        });
        assert_eq!(read, ours.replace("(InferredTypeTree", "(TypeTree"));
    }
}

#[test]
fn types_pickled_again_are_shared() {
    let Some(mut u) = universe(&[]) else { return };
    let text = "object T { val a = scala.collection.immutable.List[Long](1L, 2L) ++ List[Long](3L) }";
    let (mut tpd, names, rhss) = typed_rhss(&mut u, text, &["a"]);
    let bindings = tpd.list(&[]);
    let root = tpd.node(
        Tree::Inlined { call: None, bindings, expansion: rhss[0] },
        Span::NONE,
        tpd.get(rhss[0]).tpe,
        None,
    );
    let bytes = pickle_quote((&mut u, &tpd, &names), root, &[]).unwrap();
    let t = Tasty::parse(&bytes).unwrap();
    let ast = Ast::parse(t.section("ASTs").unwrap().bytes).unwrap();
    let named = |name: &str| t.names.iter().find(|&(r, _)| t.names.show(r) == name).unwrap().0;
    let (long, repeated) = (named("Long"), named("<repeated>"));
    let refs_to = |r: tasty::NameRef| {
        ast.nodes().filter(|(_, n)| n.tag == tasty::tags::TYPEREF && n.a == r.0 as i64).count()
    };
    assert_eq!((refs_to(long), refs_to(repeated)), (1, 1), "{}", shown_ast(&bytes));
    let shared: Vec<_> = ast.nodes().filter(|(_, n)| n.tag == tasty::tags::SHAREDtype).collect();
    assert!(shared.len() >= 3, "{}", shown_ast(&bytes));
    for (_, n) in shared {
        let target = ast.at(n.a as u32).expect("a node at the shared address");
        assert!(!matches!(ast.tag(target), tasty::tags::SHAREDtype | tasty::tags::SHAREDterm));
    }
}

#[test]
fn secondary_constructors_refer_to_their_own_type_parameters() {
    let Some(mut u) = universe(&[]) else { return };
    let text = "class C[A](xs: List[A]) { def this(x: A) = this(List(x)); val a = xs }";
    let (tpd, _, rhss) = typed_rhss(&mut u, text, &["a"]);
    let class = tpd.sym(rhss[0]).and_then(|xs| u.symbol(xs).owner).expect("C");
    let mut x_and_own = Vec::new();
    for ctor in u.decls_named(class, "<init>") {
        let decls = u.symbol(ctor).decls.clone();
        let tparam = decls.iter().copied().find(|&d| u.symbol(d).kind == Kind::TypeParam);
        let x = decls.iter().copied().find(|&d| u.symbol(d).name == "x");
        x_and_own.push((x, tparam));
    }
    let [(None, primary), (Some(x), Some(secondary))] = x_and_own[..] else { panic!("{x_and_own:?}") };
    assert_ne!(primary, Some(secondary));
    let info = u.info(x);
    assert_eq!(u.sym_of(info), Some(secondary));
}

#[test]
fn lifted_arguments_keep_the_unique_names_they_were_made_with() {
    let Some(mut u) = universe(&[]) else { return };
    let text = "final case class K(volumeId: Long, fileIndex: Long, prev: Int)
        object T {
            def at(i: Int): Long = i.toLong
            val a = K(prev = at(2).toInt, fileIndex = at(1), volumeId = at(0))
        }";
    let (mut tpd, names, rhss) = typed_rhss(&mut u, text, &["a"]);
    let bindings = tpd.list(&[]);
    let tree = Tree::Inlined { call: None, bindings, expansion: rhss[0] };
    let root = tpd.node(tree, Span::NONE, tpd.get(rhss[0]).tpe, None);
    let bytes = pickle_quote((&mut u, &tpd, &names), root, &[]).unwrap();
    let t = Tasty::parse(&bytes).unwrap();
    let shown: Vec<String> = t.names.iter().map(|(r, _)| t.names.show(r)).collect();
    for unique in ["fileIndex$1", "prev$1", "volumeId$1"] {
        let r = t.names.iter().find(|&(r, _)| t.names.show(r) == unique).map(|(r, _)| r);
        let name = r.map(|r| format!("{:?}", t.names.get(r)));
        assert!(name.as_deref().is_some_and(|n| n.contains("Unique")), "{unique}: {name:?} in {shown:?}");
    }
    assert!(!shown.iter().any(|n| ["fileInd", "pr", "ex$", "ev$"].contains(&n.as_str())), "{shown:?}");
}

/// The right-hand side of `val a` in unit `text`, quoted, pickled with positions and read back:
/// the span of its expansion and the quote's TASTy.
fn positioned_read_back(text: &str) -> Result<(Span, Vec<u8>), String> {
    let mut u = universe(&[]).ok_or("no library")?;
    let (mut tpd, mut names, rhss) = typed_rhss(&mut u, text, &["a"]);
    let source = SourceFile::new("t.scala", text);
    let (bindings, span, tpe) = (tpd.list(&[]), tpd.span(rhss[0]), tpd.get(rhss[0]).tpe);
    let root = tpd.node(Tree::Inlined { call: None, bindings, expansion: rhss[0] }, span, tpe, None);
    let quote_source = QuoteSource::of("t.scala".into(), &source, 0);
    let bytes = pickle_positioned_quote((&mut u, &mut tpd, &mut names), root, &[], &quote_source)
        .map_err(|r| r.text)?;
    let uuid_high = &Tasty::parse(&bytes).unwrap().header.uuid[8..];
    assert!(uuid_high.iter().any(|&b| b != 0), "UUID without the hash of the Positions section");
    let unit = u.root();
    let Ok(Unpickled::Quote(q)) = quote((&mut u, &mut tpd, &mut names), bytes.clone(), unit, &[]) else {
        panic!("unread")
    };
    let Tree::Inlined { expansion, .. } = *tpd.tree(q.root) else { panic!("not inlined") };
    Ok((tpd.span(expansion), bytes))
}

#[test]
fn spans_of_typed_trees_read_back_in_utf16_units() {
    let text = "object T { val é = \"ü\"; val a = é.length + 1 }";
    let Ok((read, _)) = positioned_read_back(text) else { return };
    let read = read.in_own_source();
    let start = text.find("é.length").unwrap() as u32 - 2;
    assert_eq!((read.start(), read.end()), (start, start + 12));
}

/// A quote with a library's inlined code pickles that code's spans with the library's source.
#[test]
fn quotes_with_a_library_s_inlined_code_keep_its_source() {
    if universe(&[]).is_none() {
        return;
    }
    let (read, bytes) = positioned_read_back("object T { val a = assert(1 == 1) }").expect("pickled");
    assert!(read.exists() && read.without_inlined_call().is_in_other_source(), "{read:?}");
    let source = b"Predef.scala";
    assert!(bytes.windows(source.len()).any(|w| w == source), "no source path of Predef");
}

/// The module class `name` of package `pkg`.
fn module_class(u: &mut Universe, pkg: &str, name: &str) -> SymbolId {
    let pkg = u.package(pkg).unwrap();
    let decls = u.decl(pkg, name).unwrap();
    *decls.iter().find(|&&c| u.symbol(c).kind == Kind::Class).unwrap()
}

/// The source of quote `bytes`: its path, last in the name table, and its line sizes, of the
/// source in the repository or Scala Native's checkout if there, else of the quote.
fn quote_source(bytes: &[u8]) -> QuoteSource<'static> {
    let t = Tasty::parse(bytes).unwrap();
    let last = t.names.iter().last().unwrap().0;
    let path = t.names.show(last);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = [root.join(&path), root.join("ref/scala-native").join(&path)]
        .iter()
        .find_map(|p| std::fs::read_to_string(p).ok());
    let line_sizes = match text {
        Some(text) => text_line_sizes(&text),
        None => line_sizes(t.section("Positions").unwrap().bytes).unwrap(),
    };
    QuoteSource::of_tasty(path, line_sizes)
}

/// Reads quote `file` of `tests/pickle` owned by `owner` and pickles it again: how the names or
/// the bytes differ from the file's, or with `exact` unset the trees printed without addresses,
/// if they do.
fn repickled(u: &mut Universe, owner: SymbolId, file: &str, exact: bool) -> Result<(), String> {
    let path = format!("{}/../../tests/pickle/{file}.tasty", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(path).unwrap();
    let (mut tpd, mut names) = (Tpd::default(), Names::default());
    let read = quote((&mut *u, &mut tpd, &mut names), bytes.clone(), owner, &[]);
    let Ok(Unpickled::Quote(q)) = read else { return Err(format!("{file} unread: {:?}", read.err())) };
    let source = quote_source(&bytes);
    let ours = pickle_positioned_quote((u, &mut tpd, &mut names), q.root, &q.holes, &source);
    let ours = ours.map_err(|e| format!("{file}: {}", e.text))?;
    let ((our_names, our_ast), (names, ast)) = (parts(&ours), parts(&bytes));
    if our_names != names {
        return Err(format!("{file}: names {our_names:?}, not {names:?}"));
    }
    let (printed, expected) = (shown_ast(&ours), shown_ast(&bytes));
    let same_trees =
        if exact { our_ast == ast } else { without_addresses(&printed) == without_addresses(&expected) };
    if !same_trees {
        return Err(format!("{file}: ASTs differ:\n{printed}\n{expected}"));
    }
    match if exact { ours == bytes } else { same_spans(&ours, &bytes) } {
        true => Ok(()),
        false => Err(format!("{file}: positions differ:\n{:?}\n{:?}", spans(&ours), spans(&bytes))),
    }
}

/// The spans of the Positions section of TASTy `bytes`, by address.
fn spans(bytes: &[u8]) -> Vec<(u32, TastySpan)> {
    let t = Tasty::parse(bytes).unwrap();
    let mut spans: Vec<_> =
        decode_positions(t.section("Positions").unwrap().bytes).unwrap().into_iter().collect();
    spans.sort_by_key(|&(a, _)| a);
    spans
}

/// Whether TASTy `ours` and `theirs` give the same spans in the same order, addresses aside.
fn same_spans(ours: &[u8], theirs: &[u8]) -> bool {
    let [a, b] = [ours, theirs].map(|t| spans(t).into_iter().map(|(_, s)| s).collect::<Vec<_>>());
    a == b
}

/// `printed` without the addresses of definitions and binders.
fn without_addresses(printed: &str) -> String {
    let mut out = String::new();
    let mut chars = printed.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '@' || c == '#' {
            while chars.next_if(char::is_ascii_digit).is_some() {}
        }
    }
    out
}

/// Whether each quote of `files` pickles to its bytes, or with `exact` unset to the same trees.
fn all_repickled(u: &mut Universe, owner: SymbolId, files: &[&str], exact: bool) {
    let failed: Vec<String> = files.iter().filter_map(|f| repickled(u, owner, f, exact).err()).collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn quotes_of_unsafe_package_compat_pickle_to_their_bytes() {
    let Some(mut u) = universe(&[]) else { return };
    let owner = module_class(&mut u, "scala.scalanative.unsafe", "UnsafePackageCompat$");
    all_repickled(&mut u, owner, &["unsafe-package-compat-1", "unsafe-package-compat-2"], true);
}

#[test]
fn quotes_with_definitions_pickle_to_their_bytes() {
    let Some(mut u) = universe(&["tests/pickle/probe.jar"]) else { return };
    let owner = module_class(&mut u, "probe", "Probe$");
    let quotes = [
        "probe-vals",
        "probe-defs",
        "probe-folded",
        "probe-matching",
        "probe-options",
        "probe-alternatives",
        "probe-dollar",
    ];
    all_repickled(&mut u, owner, &quotes, true);
}

/// A quote whose types refer to a class file's nested class through the `this` of its object
/// class (`shapes.Box.Shape.square`'s result), pickled to the same trees: TASTy's `TERMREFpkg`
/// stands for both a package's `this` and its reference, so the reread `shapes.Box$` of `s`'s
/// type is shared apart from the one in the `this`.
#[test]
fn quotes_with_nested_java_classes_pickle_to_their_trees() {
    let Some(mut u) = universe(&["tests/pickle/probe.jar", "tests/pickle/shapes.jar"]) else { return };
    let shapes = library_jars(Path::new("")).len() + 1;
    u.use_java_classfiles(&[shapes]).unwrap();
    let owner = module_class(&mut u, "probe", "Probe$");
    all_repickled(&mut u, owner, &["probe-nested"], false);
}

/// Quotes defining classes, read in the method that made them: pickled to the same trees, the
/// classes of their parents shared apart as in `quotes_with_package_prefixes_pickle_to_their_trees`.
#[test]
fn quotes_with_classes_pickle_to_their_trees() {
    let Some(mut u) = universe(&["tests/pickle/probe.jar"]) else { return };
    let class = module_class(&mut u, "probe", "Probe$");
    for method in ["objects", "classes", "anonymous", "selves", "bound"] {
        let owner = u.decl(class, method).unwrap()[0];
        all_repickled(&mut u, owner, &[&format!("probe-{method}")], false);
    }
}

/// Quotes whose types dotty shares apart where they refer to a package as its `this` and as a
/// reference, which TASTy writes alike: pickled to the same trees, the types shared otherwise.
#[test]
fn quotes_with_package_prefixes_pickle_to_their_trees() {
    let Some(mut u) = universe(&["tests/pickle/probe.jar"]) else { return };
    let owner = module_class(&mut u, "probe", "Probe$");
    let quotes = [
        "probe-lambda",
        "probe-function",
        "probe-fold",
        "probe-higher",
        "probe-alias",
        "probe-vars",
        "probe-tries",
        "probe-clauses",
        "probe-arrow",
    ];
    all_repickled(&mut u, owner, &quotes, false);
}
