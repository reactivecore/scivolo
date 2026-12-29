//! TASTy pickled beside the NIR on Scala Native.

mod snippet;

use lower::Backend;
use lower::output::{Lowered, nir_with_tasty};
use snippet::jars;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

fn lowered(sources: &[SourceFile]) -> Option<Lowered> {
    lowered_with(sources, false, false)
}

/// `sources` lowered with TASTy, the JDK stubs standing for the JDK's class files if `jdk_stubs`,
/// as javalib's sources if `javalib`.
fn lowered_with(sources: &[SourceFile], jdk_stubs: bool, javalib: bool) -> Option<Lowered> {
    let mut jars = jars()?;
    let jdk = jars.len()..jars.len() + usize::from(jdk_stubs);
    if jdk_stubs {
        jars.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/jdk-stubs.jar"));
    }
    let mut open = || {
        let mut u = Universe::open(&jars).unwrap();
        u.set_jdk_jars(jdk.clone());
        if javalib {
            u.set_javalib_sources();
        }
        u
    };
    let backend = (Backend::NativeWithTasty, nir_with_tasty);
    let isolated = lower::compile_isolated(
        &mut open,
        sources,
        (Config::from_options(&[]), &lower::MetUniques::default()),
        None,
        backend,
    );
    let isolated = isolated.unwrap_or_else(|r| panic!("{}", r.what));
    assert!(isolated.refused.is_empty(), "{}", isolated.refused[0].refusal.what);
    Some(isolated.out)
}

/// The tag of a name table entry that is a UTF-8 string.
const UTF8: u8 = 1;

/// Whether TASTy `bytes` has a UTF8 name `name` of under 128 bytes.
fn has_name(bytes: &[u8], name: &str) -> bool {
    let entry = [&[UTF8, 0x80 | name.len() as u8], name.as_bytes()].concat();
    bytes.windows(entry.len()).any(|w| w == entry)
}

#[test]
fn top_level_classes_are_pickled_under_their_binary_names_with_the_source_root_path() {
    let mut a = SourceFile::new("a.scala", "package p\nclass C\nobject C\nobject O");
    a.tasty_path = Some("module/src/p/a.scala".to_owned());
    let Some(out) = lowered(&[a, SourceFile::new("b.scala", "package q\nclass D")]) else { return };
    let paths: Vec<&str> = out.tasty.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["p/C.tasty", "p/O.tasty", "q/D.tasty"]);
    assert!(has_name(&out.tasty[0].bytes, "module/src/p/a.scala"));
    assert!(
        !has_name(&out.tasty[0].bytes, "a.scala"),
        "the SourceFile annotation names the NIR position name"
    );
}

#[test]
fn the_constructor_of_any_val_results_in_object_as_dotty_signs_it() {
    let Some(out) = lowered(&[SourceFile::new("v.scala", "class V(val x: Int) extends AnyVal")]) else {
        return;
    };
    let tasty = tasty::Tasty::parse(&out.tasty[0].bytes).expect("our TASTy");
    let signed: Vec<String> = tasty.names.iter().map(|(r, _)| tasty.names.show_signed(r)).collect();
    let any_val = signed.iter().find(|n| n.contains("<init>") && n.contains("scala.AnyVal"));
    assert!(any_val.is_none(), "{signed:?}");
}

#[test]
fn a_jdk_stub_annotation_is_built_as_a_java_annotation_by_its_constructor_name() {
    let source = SourceFile::new("d.scala", "class D { @Deprecated def f: Int = 1 }");
    let Some(out) = lowered_with(&[source], true, false) else { return };
    let tasty = tasty::Tasty::parse(&out.tasty[0].bytes).expect("our TASTy");
    let signed: Vec<String> = tasty.names.iter().map(|(r, _)| tasty.names.show_signed(r)).collect();
    let deprecated = signed.iter().find(|n| n.contains("<init>") && n.contains("java.lang.Deprecated"));
    assert!(deprecated.is_none(), "{signed:?}");
}

/// The `ASTs` section of TASTy `bytes`, printed.
fn shown_ast(bytes: &[u8]) -> String {
    let t = tasty::Tasty::parse(bytes).expect("our TASTy");
    let ast = tasty::Ast::parse(t.section("ASTs").expect("an ASTs section").bytes).expect("the trees");
    tasty::dump(&ast, &t.names)
}

#[test]
fn extension_methods_and_implicit_conversions_of_extern_objects_are_non_extern() {
    let source = "import scala.scalanative.unsafe.*\n@extern object lib {\n  def f(x: CInt): CInt = extern\n  \
                  implicit class Ops(val x: Int) extends AnyVal { def g: Int = x }\n  \
                  extension (x: Int) def h: Int = x\n}";
    let Some(out) = lowered(&[SourceFile::new("lib.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[0].bytes);
    let annotated = |name: &str| {
        let def = shown.lines().find(|l| l.trim_start().starts_with(&format!("DEFDEF {name}@")));
        def.unwrap_or_else(|| panic!("{name} in {shown}"))
            .contains("@new scala.scalanative.annotation.nonExtern")
    };
    assert!(annotated("Ops") && annotated("h") && !annotated("f"), "{shown}");
}

#[test]
fn non_extern_comes_before_the_written_annotations() {
    let source = "import scala.scalanative.unsafe.*\n@extern object lib {\n  \
                  extension (x: Int) @deprecated(\"d\", \"1\") def h: Int = x\n}";
    let Some(out) = lowered(&[SourceFile::new("lib.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[0].bytes);
    let def =
        shown.lines().find(|l| l.trim_start().starts_with("DEFDEF h@")).unwrap_or_else(|| panic!("{shown}"));
    let at = |name: &str| def.find(name).unwrap_or_else(|| panic!("{name} in {def}"));
    assert!(at("@new scala.scalanative.annotation.nonExtern") < at("@new deprecated"), "{def}");
}

#[test]
fn a_javalib_value_class_hashes_through_objects_by_an_identifier() {
    let source = SourceFile::new("v.scala", "package java.net\nclass V(val p: AnyRef) extends AnyVal");
    let Some(out) = lowered_with(&[source], true, true) else { return };
    let shown = shown_ast(&out.tasty[0].bytes);
    assert!(shown.contains("APPLY java.util.Objects$.this.hashCode java.net.V@"), "{shown}");
    assert!(!shown.contains("SELECTin hashCode"), "{shown}");
}

/// The trees of the first file of `sources`, javalib's sources against the JDK stubs.
fn javalib_ast(sources: &[(&str, &str)]) -> Option<String> {
    let files: Vec<SourceFile> = sources.iter().map(|&(name, text)| SourceFile::new(name, text)).collect();
    let out = lowered_with(&files, true, true)?;
    Some(shown_ast(&out.tasty[0].bytes))
}

#[test]
fn a_javalib_bind_of_scala_s_exception_alias_has_the_alias_type() {
    let user = "package java.io\nobject W {\n  def f(g: () => Unit): Unit =\n    try g() catch { case e: InterruptedException => () }\n}";
    let lang = "package java.lang\nclass Throwable extends Object with java.io.Serializable\n\
                class Exception extends Throwable\nclass InterruptedException extends Exception";
    let Some(shown) = javalib_ast(&[("w.scala", user), ("lang.scala", lang)]) else { return };
    let bind = shown.lines().skip_while(|l| !l.contains("BIND e@")).nth(1).unwrap_or_default();
    assert_eq!(bind.trim(), "scala.package.InterruptedException", "{shown}");
}

#[test]
fn a_javalib_class_read_by_name_from_tasty_is_pickled_by_name() {
    let user = "package java.lang\nclass Thread extends Runnable { def run(): Unit = () }\nobject Thread {\n  \
                def t(): Thread = scala.scalanative.runtime.NativeThread.currentThread match {\n    \
                case null => null\n    case th => th\n  }\n}";
    let Some(shown) = javalib_ast(&[("thread.scala", user)]) else { return };
    let bind = shown.lines().skip_while(|l| !l.contains("BIND th@")).nth(1).unwrap_or_default();
    assert_eq!(bind.trim(), "java.lang.Thread", "{shown}");
}

#[test]
fn a_javalib_jdk_annotation_of_a_local_value_names_its_argument() {
    let user = "package java.io\nobject W {\n  def s(x: AnyRef): Int = { @SuppressWarnings(Array(\"unchecked\")) val y = x; 1 }\n}";
    let Some(shown) = javalib_ast(&[("w.scala", user)]) else { return };
    assert!(shown.contains("@new SuppressWarnings.<init>(NAMEDARG("), "{shown}");
}

#[test]
fn a_javalib_call_of_a_nullary_jdk_method_is_applied() {
    let user = "package java.io\nobject W {\n  def i(x: java.time.Instant): Long = x.getEpochSecond\n}";
    let Some(shown) = javalib_ast(&[("w.scala", user)]) else { return };
    assert!(shown.contains("SELECTin getEpochSecond"), "{shown}");
}

#[test]
fn a_sum_mirror_s_ordinal_matches_its_parameter_unchecked() {
    let source = "sealed trait Dir\nobject Dir { case object Up extends Dir; case object Down extends Dir }";
    let Some(out) = lowered(&[SourceFile::new("dir.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[0].bytes);
    let ordinal = shown.split("DEFDEF ordinal").nth(1).unwrap_or_else(|| panic!("{shown}"));
    let selector = ordinal.lines().skip_while(|l| !l.contains("MATCH")).nth(1).unwrap_or_default();
    assert!(selector.contains("TYPED") && ordinal.contains("scala.unchecked"), "{ordinal}");
}

/// The line of `shown` with the first type pattern binding a wildcard.
fn wildcard_bind(shown: &str) -> &str {
    let line = shown.lines().find(|l| l.contains("[BIND("));
    line.unwrap_or_else(|| panic!("{shown}")).trim()
}

#[test]
fn a_wildcard_of_a_secondary_constructor_s_pattern_is_bounded_by_the_class_s_parameter() {
    let source = "trait Coll[A]\nclass PQ[E] private (internal: Boolean) extends Coll[E] {\n  \
                  def this(c: Coll[? <: E]) = this(c match {\n    case c: PQ[?] => true\n    \
                  case _ => false\n  })\n}";
    let Some(out) = lowered(&[SourceFile::new("pq.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[1].bytes);
    let bind = wildcard_bind(&shown);
    assert!(bind.starts_with("PQ[BIND(>: scala.Nothing <: <empty>.this.PQ@"), "{bind}");
}

#[test]
fn a_wildcard_keeps_its_declared_bound_where_the_selector_s_is_its_alias() {
    let source = "trait R[V]\ntrait T[V <: AnyRef] extends R[V]\nobject A {\n  \
                  def f(x: R[AnyRef]): Int = x match {\n    case t: T[?] => 1\n    case _ => 0\n  }\n}";
    let Some(out) = lowered(&[SourceFile::new("a.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[2].bytes);
    let bind = wildcard_bind(&shown);
    assert!(bind.starts_with("T[BIND(>: java.lang.Object <: scala.AnyRef, "), "{bind}");
}

#[test]
fn a_by_name_implicit_s_dictionary_has_unique_names_where_defined_and_referred_to() {
    let source = "trait Show[T]:\n  def show(t: T): String\ncase class Rec(next: Option[Rec])\n\
                  object Show:\n  given opt[T](using s: => Show[T]): Show[Option[T]] with\n    \
                  def show(t: Option[T]): String = t.fold(\"None\")(x => s.show(x))\n  \
                  given rec(using s: => Show[Option[Rec]]): Show[Rec] with\n    \
                  def show(t: Rec): String = s.show(t.next)\n\
                  @main def lazyimp(): Unit = println(summon[Show[Rec]].show(Rec(None)))\n";
    let Some(out) = lowered(&[SourceFile::new("lazyimp.scala", source)]) else { return };
    let plain = ["$_lazy_implicit_", "$_lazy_implicit_$1", "$_lazy_implicit_$2", "_$_$$_lazy_implicit_$2"];
    for t in &out.tasty {
        assert!(plain.iter().all(|n| !has_name(&t.bytes, n)), "{}", shown_ast(&t.bytes));
    }
    assert!(out.tasty.iter().any(|t| has_name(&t.bytes, "$_lazy_implicit_$")));
}

#[test]
fn written_names_spelled_like_unique_names_are_simple_names() {
    let source = "object LiftProbe {\n  def h(): Long = { val `fileIndex$1` = 7L; `fileIndex$1` }\n  \
                  def m(): Int = { val `x$proxy1` = 3; `x$proxy1` }\n  def w(): Int = { val `_$1` = 4; `_$1` }\n  \
                  def c(): Int = { val `canThrow$1` = 5; `canThrow$1` }\n}\n";
    let Some(out) = lowered(&[SourceFile::new("liftprobe.scala", source)]) else { return };
    let ast = shown_ast(&out.tasty[0].bytes);
    for simple in ["fileIndex$1", "x$proxy1", "_$1", "canThrow$1"] {
        assert!(has_name(&out.tasty[0].bytes, simple), "{simple}: {ast}");
    }
    for part in ["fileIndex", "$proxy", "canThrow"] {
        assert!(!has_name(&out.tasty[0].bytes, part), "{part}: {ast}");
    }
}

#[test]
fn made_names_also_written_in_another_file_keep_their_kind() {
    let a = "object A {\n  def f(xs: List[Int]): List[Int] = xs.map(_ + 1)\n}\n";
    let b = "object B {\n  def g(): Int = { val `_$1` = 4; `_$1` }\n}\n";
    let Some(out) = lowered(&[SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)]) else { return };
    let a = out.tasty.iter().find(|f| f.path == "A.tasty").expect("A's TASTy");
    assert!(has_name(&a.bytes, "_$"), "{}", shown_ast(&a.bytes));
}

#[test]
fn a_companion_s_ordinal_refers_to_the_objects_of_a_nested_sum_by_their_paths() {
    let source = "object W {\n  sealed trait T\n  object T {\n    case object A extends T\n    case object B extends T\n  }\n}";
    let Some(out) = lowered(&[SourceFile::new("w.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[0].bytes);
    let ordinal = shown.split("DEFDEF ordinal").nth(1).unwrap_or_else(|| panic!("{shown}"));
    let cases = ordinal.split("CASEDEF").nth(1).unwrap_or_else(|| panic!("{ordinal}"));
    assert!(cases.contains("IDENT _: <empty>.this.W@") && !cases.contains(".this.T$"), "{cases}");
}

#[test]
fn a_type_parameter_of_a_renamed_jdk_class_is_referred_to_by_its_jdk_name() {
    let source = "object O {\n  def read[B](c: Class[B]): B = null.asInstanceOf[B]\n  \
                  def f(cls: Class[?]) = read(cls)\n}";
    let Some(out) = lowered(&[SourceFile::new("o.scala", source)]) else { return };
    let bytes = &out.tasty[0].bytes;
    assert!(has_name(bytes, "T") && !has_name(bytes, "A"), "{}", shown_ast(bytes));
}

#[test]
fn values_of_one_rhs_share_its_written_leaves_but_not_overloads_and_inferred_arguments() {
    let source = "import scala.scalanative.unsafe.*\nobject W {\n  \
                  def f(): Unit = Zone.acquire { implicit z =>\n    val a, b = alloc[CInt]()\n    ()\n  }\n}";
    let Some(out) = lowered(&[SourceFile::new("w.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[0].bytes);
    let rhs: Vec<&str> = shown.lines().skip_while(|l| !l.contains("VALDEF b@")).skip(1).take(5).collect();
    let shared: Vec<&str> = rhs.iter().map(|l| l.trim()).filter(|l| l.starts_with("SHAREDterm")).collect();
    assert!(matches!(shared[..], [s] if s.ends_with("IDENTtpt")), "{shown}");
}

#[test]
fn values_of_one_rhs_share_a_written_tree_whose_parts_they_share_but_not_an_inserted_apply() {
    let source = "class N[E]\nclass M private () { def this(s: String) = this() }\nclass D[E] {\n  \
                  def f(): Unit = {\n    var h, p = null.asInstanceOf[N[E]]\n    \
                  val a, b = List(\"x\")\n    val c, d = new M(\"x\")\n    h = p\n  }\n}";
    let Some(out) = lowered(&[SourceFile::new("d.scala", source)]) else { return };
    let d = out.tasty.iter().find(|f| f.path == "D.tasty").expect("D's TASTy");
    let shown = shown_ast(&d.bytes);
    let rhs = |v: &str| -> Vec<String> {
        let lines = shown.lines().skip_while(|l| !l.contains(&format!("VALDEF {v}@"))).skip(1);
        lines.take(4).map(|l| l.trim().to_owned()).collect()
    };
    assert!(rhs("p")[0].starts_with("SHAREDterm"), "{shown}");
    let b = rhs("b");
    assert!(b[2] == "SELECTin apply" && b[3].starts_with("SHAREDterm"), "{shown}");
    assert!(rhs("d")[0].starts_with("SHAREDterm"), "{shown}");
}

#[test]
fn a_typed_pattern_s_variable_has_the_simplified_pattern_type_and_its_wildcard_the_written_one() {
    let source = "import java.util.{Collection, RandomAccess}\nobject P {\n  \
                  def g(t: Collection[String]): Int = t match {\n    \
                  case l: java.util.List[String] with RandomAccess @unchecked => l.size()\n    case _ => 0\n  }\n}";
    let Some(out) = lowered(&[SourceFile::new("p.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[0].bytes);
    let mut lines = shown.lines().skip_while(|l| !l.contains("BIND l@")).skip(1);
    let bind = lines.next().unwrap_or_else(|| panic!("{shown}"));
    let wildcard = lines.find(|l| l.contains("IDENT _:")).unwrap_or_else(|| panic!("{shown}"));
    assert!(bind.trim() == "(java.util.RandomAccess & java.util.List[scala.Predef.String])", "{shown}");
    assert!(
        wildcard.contains("List[scala.Predef.String] & java.util.RandomAccess @new unchecked"),
        "{shown}"
    );
}

#[test]
fn a_tuple_s_element_type_a_typed_pattern_gives_is_another_annotated_type_than_the_pattern_s() {
    let source = "import java.util.Set\nobject P {\n  def set(p: Set[String]): Unit = ()\n  \
                  def f(name: String, value: Object): Unit =\n    (name, value) match {\n      \
                  case (\"p\", s: Set[String @unchecked]) => set(s)\n      case _ => ()\n    }\n}";
    let Some(out) = lowered(&[SourceFile::new("p.scala", source)]) else { return };
    let t = tasty::Tasty::parse(&out.tasty[0].bytes).expect("our TASTy");
    let ast = tasty::Ast::parse(t.section("ASTs").expect("an ASTs section").bytes).expect("the trees");
    use tasty::tags::{ANNOTATEDtype, SHAREDterm};
    let annotated: Vec<bool> = (ast.nodes())
        .filter(|&(id, _)| ast.tag(id) == ANNOTATEDtype)
        .map(|(id, _)| ast.kids(id).last().is_some_and(|&k| ast.tag(k) == SHAREDterm))
        .collect();
    assert_eq!(annotated, [false, true], "{}", shown_ast(&out.tasty[0].bytes));
}

#[test]
fn a_javalib_wildcard_of_comparable_is_bounded_as_the_jdk_s_type_parameter() {
    let user = "package java.util\nobject W {\n  \
                def f(x: AnyRef): Int = x match {\n    case _: Comparable[?] => 1\n    case _ => 0\n  }\n}";
    let Some(shown) = javalib_ast(&[("w.scala", user)]) else { return };
    let bind = wildcard_bind(&shown);
    assert!(
        bind.starts_with("Comparable[BIND(>: scala.Nothing <: <special-ops>.<FromJavaObject>, "),
        "{bind}"
    );
}

#[test]
fn a_jdk_stub_s_static_nested_class_has_its_companion_s_class_as_prefix() {
    let user = "package java.util\nobject W {\n  \
                def f(s: java.io.ObjectOutputStream): Unit = { val p = s.putFields(); () }\n}";
    let Some(shown) = javalib_ast(&[("w.scala", user)]) else { return };
    let p = shown.lines().find(|l| l.contains("VALDEF p@")).unwrap_or_default();
    assert!(p.ends_with(": java.io.ObjectOutputStream$.PutField"), "{shown}");
}

#[test]
fn a_match_type_alias_keeps_its_match_type_tree_bounded_by_the_inferred_lub() {
    let source = "class A\nclass B\nobject M {\n  type F[T] = T match {\n    case Int => A\n    \
                  case List[t] => Option[t]\n    case _ => B\n  }\n}";
    let Some(out) = lowered(&[SourceFile::new("m.scala", source)]) else { return };
    let bytes = &out.tasty[2].bytes;
    let t = tasty::Tasty::parse(bytes).expect("our TASTy");
    let ast = tasty::Ast::parse(t.section("ASTs").expect("an ASTs section").bytes).expect("the trees");
    use tasty::tags::{APPLIEDtpt, BIND, CASEDEF, IDENTtpt, MATCHtpt, ORtype};
    let Some((m, _)) = ast.nodes().find(|&(id, _)| ast.tag(id) == MATCHtpt) else {
        panic!("{}", shown_ast(bytes))
    };
    let tags = |id| -> Vec<u8> { ast.kids(id).iter().map(|&k| ast.tag(ast.deref(k))).collect() };
    let kids = tags(m);
    assert!(kids[0] == ORtype && kids[2..] == [CASEDEF; 3], "{}", shown_ast(bytes));
    assert_eq!(tags(ast.kids(m)[0])[0], ORtype, "{}", shown_ast(bytes));
    let list = ast.kids(ast.kids(m)[3])[0];
    assert_eq!(tags(list), [IDENTtpt, BIND], "{}", shown_ast(bytes));
    assert_eq!(ast.tag(ast.kids(ast.kids(m)[3])[1]), APPLIEDtpt, "{}", shown_ast(bytes));
}

#[test]
fn a_match_type_nested_in_a_bounded_one_is_bounded_by_the_lub_of_its_cases() {
    let source = "class A\nclass B extends A\nclass C extends A\nobject M {\n  type F[X, Y] <: A = X match {\n    \
                  case Int => Y match {\n      case Int => B\n      case _   => C\n    }\n    \
                  case _ => B\n  }\n}";
    let Some(out) = lowered(&[SourceFile::new("nested.scala", source)]) else { return };
    let m = out.tasty.iter().find(|f| f.path == "M.tasty").expect("M's TASTy");
    let bytes = &m.bytes;
    let t = tasty::Tasty::parse(bytes).expect("our TASTy");
    let ast = tasty::Ast::parse(t.section("ASTs").expect("an ASTs section").bytes).expect("the trees");
    use tasty::tags::{IDENTtpt, MATCHtpt, ORtype};
    let matches: Vec<_> = ast.nodes().filter(|&(id, _)| ast.tag(id) == MATCHtpt).map(|(id, _)| id).collect();
    let bound = |m| ast.tag(ast.deref(ast.kids(m)[0]));
    assert!(matches.len() == 2 && bound(matches[0]) == IDENTtpt, "{}", shown_ast(bytes));
    assert_eq!(bound(matches[1]), ORtype, "{}", shown_ast(bytes));
}

#[test]
fn a_recursive_match_type_alias_keeps_its_match_type_tree_without_a_bound() {
    let source = "import scala.compiletime.ops.int.S\nobject L {\n  type Len[T <: Tuple] = T match {\n    \
                  case EmptyTuple => 0\n    case h *: t => S[Len[t]]\n  }\n}";
    let Some(out) = lowered(&[SourceFile::new("l.scala", source)]) else { return };
    let bytes = &out.tasty[0].bytes;
    let t = tasty::Tasty::parse(bytes).expect("our TASTy");
    let ast = tasty::Ast::parse(t.section("ASTs").expect("an ASTs section").bytes).expect("the trees");
    use tasty::tags::{CASEDEF, MATCHtpt};
    let Some((m, _)) = ast.nodes().find(|&(id, _)| ast.tag(id) == MATCHtpt) else {
        panic!("{}", shown_ast(bytes))
    };
    let kids: Vec<u8> = ast.kids(m).iter().map(|&k| ast.tag(ast.deref(k))).collect();
    assert!(kids.len() == 3 && kids[0] != CASEDEF && kids[1..] == [CASEDEF; 2], "{}", shown_ast(bytes));
}

#[test]
fn a_jdk_stub_refers_to_the_members_of_a_package_through_its_this_as_a_class_file_does() {
    let Some(mut jars) = jars() else { return };
    let jdk = jars.len()..jars.len() + 1;
    jars.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/jdk-stubs.jar"));
    let mut u = Universe::open(&jars).unwrap();
    u.set_jdk_jars(jdk);
    let lang = u.package("java.lang").expect("java.lang");
    let class = u.decl(lang, "SuppressWarnings").unwrap().into_iter().find(|&s| u.is_class(s)).unwrap();
    let value = u.decl(class, "value").unwrap()[0];
    let info = u.info(value);
    let result = u.result_type(info);
    let string = u.applied(result).map(|(_, args)| args[0]).expect("Array[String]");
    let prefix = match *u.ty(string) {
        tasty::Type::Sym(Some(p), _) | tasty::Type::TypeRef(p, _) => p,
        t => panic!("{t:?}"),
    };
    assert!(matches!(u.ty(prefix), tasty::Type::This(_)), "{:?}", u.ty(prefix));
}

#[test]
fn an_object_s_class_types_its_annotation_again_sharing_the_trees_typed_in_place() {
    let source = "@SuppressWarnings(Array(\"serial\"))\nobject O";
    let Some(out) = lowered_with(&[SourceFile::new("o.scala", source)], true, false) else { return };
    let t = tasty::Tasty::parse(&out.tasty[0].bytes).expect("our TASTy");
    let ast = tasty::Ast::parse(t.section("ASTs").expect("an ASTs section").bytes).expect("the trees");
    use tasty::tags::{ANNOTATION, APPLY, NAMEDARG};
    let trees: Vec<u8> = (ast.nodes())
        .filter(|&(id, _)| ast.tag(id) == ANNOTATION)
        .filter_map(|(id, _)| ast.kids(id).get(1).map(|&k| ast.tag(k)))
        .collect();
    let apply_of_named_arg =
        |id| ast.tag(id) == APPLY && ast.kids(id).iter().any(|&k| ast.tag(k) == NAMEDARG);
    let annots = ast.nodes().filter(|&(id, _)| apply_of_named_arg(id)).count();
    assert!(
        trees.iter().filter(|&&t| t == APPLY).count() == 3 && annots == 2,
        "{}",
        shown_ast(&out.tasty[0].bytes)
    );
}

#[test]
fn a_method_a_refinement_of_the_qualifier_gives_is_selected_from_it_by_the_refined_signature() {
    let source = "trait A { def owner(): AnyRef }\nclass C {\n  \
                  private def a = new A { override def owner(): String = \"o\" }\n  def f: AnyRef = a.owner()\n}";
    let Some(out) = lowered(&[SourceFile::new("c.scala", source)]) else { return };
    let c = out.tasty.iter().find(|f| f.path == "C.tasty").expect("C's TASTy");
    let shown = shown_ast(&c.bytes);
    let f = shown.split("DEFDEF f@").nth(1).unwrap_or_else(|| panic!("{shown}"));
    assert!(f.contains("SELECT owner") && !f.contains("SELECTin"), "{f}");
    let t = tasty::Tasty::parse(&c.bytes).expect("our TASTy");
    let signed: Vec<String> = t.names.iter().map(|(r, _)| t.names.show_signed(r)).collect();
    assert!(signed.iter().any(|n| n.contains("owner") && n.contains("java.lang.String")), "{signed:?}");
}

#[test]
fn a_selection_of_a_pattern_definition_s_value_has_its_unique_name() {
    let source = "class Multi(p: (Int, Int)) {\n  private val (a, b) = p\n  def s: Int = a + b\n}";
    let Some(out) = lowered(&[SourceFile::new("m.scala", source)]) else { return };
    let shown = shown_ast(&out.tasty[0].bytes);
    assert!(shown.contains("SELECT _1") && !has_name(&out.tasty[0].bytes, "$2$"), "{shown}");
}

#[test]
fn a_capture_checked_case_class_is_pickled_before_a_file_without_capture_checking() {
    let captures =
        "import language.experimental.captureChecking\nclass A\nclass B\ncase class K(a: A^, b: B^{a})";
    let sources = [SourceFile::new("a.scala", captures), SourceFile::new("b.scala", "case class D(x: Int)")];
    let Some(out) = lowered(&sources) else { return };
    assert!(out.unpickled.is_empty(), "{:?}", out.unpickled);
    let paths: Vec<&str> = out.tasty.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["A.tasty", "B.tasty", "K.tasty", "D.tasty"]);
}
