//! The API hashes scivolo-jvm reports under `--zinc-api`: what changes them and what does not.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The hashes of a class: its shell, its private fields and whether it declares a macro, and per
/// name and scope the hash of its members.
#[derive(Debug, PartialEq)]
struct Hashes {
    shell: String,
    private: String,
    has_macro: String,
    names: BTreeMap<(String, String), String>,
}

/// Compiles `files` (name, text) into tmp/jvm-test/zinc-api-`name`/`run`, with `cp` on the class
/// path, and returns the hashes of each class by name and kind.
fn hashes(name: &str, run: &str, cp: &[&str], files: &[(&str, &str)]) -> BTreeMap<(String, String), Hashes> {
    let dir = root().join("tmp/jvm-test").join(format!("zinc-api-{name}")).join(run);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let paths: Vec<PathBuf> = files
        .iter()
        .map(|(file, text)| {
            std::fs::write(dir.join(file), text).expect("a source");
            dir.join(file)
        })
        .collect();
    let report = dir.join("report.tsv");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cmd.args(["--no-javac", "--zinc-api", "--report"]).arg(&report).arg("-d").arg(dir.join("out"));
    for c in cp {
        cmd.arg("--cp").arg(dir.join("..").join(c).join("out"));
    }
    let output = cmd.args(&paths).output().expect("running scivolo-jvm");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let text = std::fs::read_to_string(&report).expect("a report");
    let mut out = BTreeMap::new();
    let mut current = None;
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "api" => {
                let key = (f[2].to_owned(), f[3].to_owned());
                let (shell, private, has_macro) = (f[9].to_owned(), f[10].to_owned(), f[11].to_owned());
                out.insert(key.clone(), Hashes { shell, private, has_macro, names: BTreeMap::new() });
                current = Some(key);
            }
            "name" => {
                let class = out.get_mut(current.as_ref().expect("an api record before")).expect("a class");
                class.names.insert((f[1].to_owned(), f[2].to_owned()), f[3].to_owned());
            }
            "def" => {}
            _ => current = None,
        }
    }
    out
}

/// The hashes of class `class` of kind `kind`.
fn class<'a>(all: &'a BTreeMap<(String, String), Hashes>, class: &str, kind: &str) -> &'a Hashes {
    all.get(&(class.to_owned(), kind.to_owned())).unwrap_or_else(|| panic!("no {kind} {class} in {all:?}"))
}

/// The hash of the members named `name` in scope `Default`.
fn member<'a>(h: &'a Hashes, name: &str) -> &'a str {
    h.names.get(&(name.to_owned(), "Default".to_owned())).unwrap_or_else(|| panic!("no {name} in {h:?}"))
}

#[test]
fn keeps_the_hashes_over_body_comment_and_position_edits() {
    let before = "package h\nclass A:\n  def f: Int = 1\n  def g(x: Int): Int = x\n";
    let after = "package h\n\n// a comment\nclass A:\n\n  def f: Int = 2 // another body\n  def g(x: Int): Int = x + 0\n";
    let a = hashes("body", "before", &[], &[("A.scala", before)]);
    let b = hashes("body", "after", &[], &[("A.scala", after)]);
    assert_eq!(a, b);
    assert!(!a.is_empty());
}

#[test]
fn changes_the_hash_of_a_changed_signature_only() {
    let before = "package h\nclass A:\n  def f: Int = 1\n  def g(x: Int): Int = x\n";
    let after = "package h\nclass A:\n  def f: Long = 1\n  def g(x: Int): Int = x\n";
    let a = hashes("signature", "before", &[], &[("A.scala", before)]);
    let b = hashes("signature", "after", &[], &[("A.scala", after)]);
    let (a, b) = (class(&a, "h.A", "class"), class(&b, "h.A", "class"));
    assert_ne!(member(a, "f"), member(b, "f"));
    assert_eq!(member(a, "g"), member(b, "g"));
    assert_eq!(a.shell, b.shell);
}

#[test]
fn changes_the_hash_of_an_inline_method_with_its_body() {
    let before = "package h\nobject A:\n  inline def h: Int = 1\n  def k: Int = 1\n";
    let after = "package h\nobject A:\n  inline def h: Int = 2\n  def k: Int = 2\n";
    let a = hashes("inline", "before", &[], &[("A.scala", before)]);
    let b = hashes("inline", "after", &[], &[("A.scala", after)]);
    let (a, b) = (class(&a, "h.A", "object"), class(&b, "h.A", "object"));
    assert_ne!(member(a, "h"), member(b, "h"));
    assert_eq!(member(a, "k"), member(b, "k"));
}

#[test]
fn changes_the_hash_of_an_inline_method_with_a_constant_spelled_as_a_made_name() {
    let source = |text: &str| {
        format!(
            "package h\nobject A:\n  inline def h: String = \"{text}\"\n  inline val v = \"{text}\"\n  inline def w: String = v\n"
        )
    };
    let a = hashes("constant", "before", &[], &[("A.scala", &source("x$1"))]);
    let b = hashes("constant", "after", &[], &[("A.scala", &source("x$2"))]);
    let (a, b) = (class(&a, "h.A", "object"), class(&b, "h.A", "object"));
    assert_ne!(member(a, "h"), member(b, "h"));
    assert_ne!(member(a, "w"), member(b, "w"));
}

#[test]
fn keeps_the_hash_of_an_inline_method_when_a_body_before_it_makes_names() {
    let source = |body: &str| {
        format!(
            "package h\nobject A:\n  def c[T](f: Int ?=> T): T = f(using 1)\n  def b: Int = {body}\n  \
             inline def h: Int = c(summon[Int]) + c(1)\n"
        )
    };
    let a = hashes("made", "before", &[], &[("A.scala", &source("1"))]);
    let b = hashes("made", "after", &[], &[("A.scala", &source("c(summon[Int]) + c(2)"))]);
    let (a, b) = (class(&a, "h.A", "object"), class(&b, "h.A", "object"));
    assert_eq!(member(a, "h"), member(b, "h"));
}

#[test]
fn changes_the_hash_of_an_inline_method_with_the_inline_methods_it_calls() {
    let outer = "package h\nobject A:\n  inline def outer: Int = inner + X.inner\n  inline def inner: Int = ";
    let lib = |v: &str| format!("package h\nobject X:\n  inline def inner: Int = {v}\n");
    let run = |name: &str, here: &str, there: &str| {
        hashes("nested", &format!("lib-{name}"), &[], &[("X.scala", &lib(there))]);
        let all =
            hashes("nested", name, &[&format!("lib-{name}")], &[("A.scala", &format!("{outer}{here}\n"))]);
        member(class(&all, "h.A", "object"), "outer").to_owned()
    };
    let base = run("base", "1", "1");
    assert_ne!(base, run("here", "2", "1"), "an inline method of the same file");
    assert_ne!(base, run("there", "1", "2"), "an inline method read from TASTy");
    assert_eq!(base, run("same", "1", "1"));
    let both = [("X.scala", lib("1")), ("A.scala", format!("{outer}1\n"))];
    let together = hashes("nested", "together", &[], &both.each_ref().map(|(f, t)| (*f, t.as_str())));
    assert_eq!(base, member(class(&together, "h.A", "object"), "outer"), "X compiled with A");
}

#[test]
fn changes_the_hash_of_a_type_member_with_the_variances_of_its_parameters() {
    let src = |v: &str| {
        format!(
            "package h\ntrait K:\n  type F[{v}X]\n  type G = [X] =>> List[X]\n  type M = Map[String, Int]\n  println(0)\n"
        )
    };
    let a = hashes("variance", "plain", &[], &[("K.scala", &src(""))]);
    let b = hashes("variance", "co", &[], &[("K.scala", &src("+"))]);
    let sub = "package h\ntrait S extends K\n";
    let full = hashes("variance", "full", &[], &[("K.scala", &src("+")), ("S.scala", sub)]);
    let subset = hashes("variance", "subset", &["co"], &[("S.scala", sub)]);
    assert_eq!(class(&full, "h.S", "trait"), class(&subset, "h.S", "trait"));
    assert_ne!(member(class(&a, "h.K", "trait"), "F"), member(class(&b, "h.K", "trait"), "F"));
}

#[test]
fn changes_the_hash_of_a_member_with_a_part_of_its_type_nested_deep() {
    let arrows = "Int => ".repeat(16);
    let src = |last: &str| format!("package h\nobject O:\n  def f: {arrows}{last} = ???\n");
    let a = hashes("deep", "before", &[], &[("A.scala", &src("Int"))]);
    let b = hashes("deep", "after", &[], &[("A.scala", &src("Long"))]);
    assert_ne!(member(class(&a, "h.O", "object"), "f"), member(class(&b, "h.O", "object"), "f"));
}

/// #973: match aliases that do not reduce, as iron's `V1 + ", " + V2`, are not written out; a change
/// of one changes its own hash only.
#[test]
fn keeps_match_aliases_in_signatures() {
    let src = |last: &str| {
        format!(
            "package h\nobject O:\n  type Plus[A, B] = (A, B) match\n    case (String, ?) => (A, B)\n    \
             case _ => {last}\n  def f[X]: Option[Plus[X, 1]] = None\n"
        )
    };
    let a = hashes("matchalias", "before", &[], &[("A.scala", &src("A"))]);
    let b = hashes("matchalias", "after", &[], &[("A.scala", &src("B"))]);
    let (a, b) = (class(&a, "h.O", "object"), class(&b, "h.O", "object"));
    assert_ne!(member(a, "Plus"), member(b, "Plus"));
    assert_eq!(member(a, "f"), member(b, "f"));
}

#[test]
fn changes_the_hash_of_an_opaque_type_with_its_right_hand_side() {
    let src = |rhs: &str| {
        format!("package h\nopaque type Top = {rhs}\nobject O:\n  opaque type T = {rhs}\n  def mk: T = 1\n")
    };
    let a = hashes("opaque", "before", &[], &[("A.scala", &src("Int"))]);
    let b = hashes("opaque", "after", &[], &[("A.scala", &src("Long"))]);
    let (oa, ob) = (class(&a, "h.O", "object"), class(&b, "h.O", "object"));
    assert_ne!(member(oa, "T"), member(ob, "T"));
    let (pa, pb) = (class(&a, "h.A$package", "object"), class(&b, "h.A$package", "object"));
    assert_ne!(member(pa, "Top"), member(pb, "Top"));
}

#[test]
fn changes_the_hash_of_a_method_with_the_defaults_of_its_parameters() {
    let src = |p: &str| format!("package h\nclass A:\n  def f({p}): Int = x\n");
    let a = hashes("defaults", "none", &[], &[("A.scala", &src("x: Int"))]);
    let b = hashes("defaults", "one", &[], &[("A.scala", &src("x: Int = 1"))]);
    let c = hashes("defaults", "other", &[], &[("A.scala", &src("x: Int = 2"))]);
    let (a, b, c) = (class(&a, "h.A", "class"), class(&b, "h.A", "class"), class(&c, "h.A", "class"));
    assert_ne!(member(a, "f"), member(b, "f"));
    assert_eq!(member(b, "f"), member(c, "f"));
}

#[test]
fn names_a_constructor_as_its_uses_do() {
    let before = "package h\nclass A(x: Int)\n";
    let after = "package h\nclass A(x: Int, y: Int)\n";
    let a = hashes("constructor", "before", &[], &[("A.scala", before)]);
    let b = hashes("constructor", "after", &[], &[("A.scala", after)]);
    let (a, b) = (class(&a, "h.A", "class"), class(&b, "h.A", "class"));
    assert_ne!(member(a, "h;A;init;"), member(b, "h;A;init;"));
    assert_eq!(member(a, "java;lang;Object;init;"), member(b, "java;lang;Object;init;"));
}

#[test]
fn changes_the_hash_of_a_member_with_its_annotation_arguments() {
    let before = "package h\nclass A:\n  @deprecated(\"old\") def f: Int = 1\n  def g: Int = 1\n";
    let after = "package h\nclass A:\n  @deprecated(\"older\") def f: Int = 1\n  def g: Int = 1\n";
    let a = hashes("annotation", "before", &[], &[("A.scala", before)]);
    let b = hashes("annotation", "after", &[], &[("A.scala", after)]);
    let (a, b) = (class(&a, "h.A", "class"), class(&b, "h.A", "class"));
    assert_ne!(member(a, "f"), member(b, "f"));
    assert_eq!(member(a, "g"), member(b, "g"));
}

#[test]
fn changes_the_hash_of_a_member_with_an_annotation_argument_in_its_type() {
    let source = |arg: &str| {
        format!(
            "package h\nclass Ann(x: Int) extends scala.annotation.StaticAnnotation\nclass A:\n  \
             def f: Int @Ann({arg}) = 1\n  def p(x: Int @Ann({arg})): Int = x\n  def g: Int = 1\n"
        )
    };
    let a = hashes("type-annotation", "before", &[], &[("A.scala", &source("1"))]);
    let b = hashes("type-annotation", "after", &[], &[("A.scala", &source("2"))]);
    let (a, b) = (class(&a, "h.A", "class"), class(&b, "h.A", "class"));
    assert_ne!(member(a, "f"), member(b, "f"));
    assert_ne!(member(a, "p"), member(b, "p"));
    assert_eq!(member(a, "g"), member(b, "g"));
}

#[test]
fn gives_inherited_members_the_same_hashes_with_the_base_compiled_alongside_or_read_from_tasty() {
    let base = "package h\nclass Base(val v: Int, var w: Int, p: Int):\n  \
                protected[h] def prot: Int = p\n  private[h] def pq: Int = 3\n  \
                opaque type O = Int\n  opaque type OB <: AnyVal = Int\n  \
                opaque type OF[X] <: AnyRef = List[X]\n  \
                def refined: { def foo: Int } = ???\n  \
                type M[X] = X match\n    case Int => String\n    case _ => Int\n  \
                type HK[F[_ <: AnyRef]] = Int\n  def hk[F[_ <: AnyRef]]: Int = 1\n  \
                def va(xs: Int*): Int = xs.length\n";
    let sub = "package h\nclass S extends Base(1, 2, 3)\n";
    let full = hashes("inherited", "full", &[], &[("L.scala", base), ("S.scala", sub)]);
    hashes("inherited", "base", &[], &[("L.scala", base)]);
    let subset = hashes("inherited", "subset", &["base"], &[("S.scala", sub)]);
    let (full, subset) = (class(&full, "h.S", "class"), class(&subset, "h.S", "class"));
    let differ: Vec<_> = full.names.iter().filter(|(k, v)| subset.names.get(*k) != Some(*v)).collect();
    assert!(differ.is_empty(), "differ: {differ:?}");
    assert_eq!(full, subset);
}

#[test]
fn changes_the_shell_of_a_sealed_class_with_its_children() {
    let before = "package h\nsealed trait S\nclass C1 extends S\n";
    let after = "package h\nsealed trait S\nclass C1 extends S\nclass C2 extends S\n";
    let a = hashes("sealed", "before", &[], &[("S.scala", before)]);
    let b = hashes("sealed", "after", &[], &[("S.scala", after)]);
    assert_ne!(class(&a, "h.S", "trait").shell, class(&b, "h.S", "trait").shell);
    assert_eq!(class(&a, "h.C1", "class"), class(&b, "h.C1", "class"));
}

#[test]
fn changes_the_private_hash_of_a_trait_with_its_private_fields_only() {
    let before = "package h\ntrait T:\n  private val a: Int = 1\n  def f: Int = a\n";
    let after =
        "package h\ntrait T:\n  private val a: Int = 1\n  private val b: Int = 2\n  def f: Int = a + b\n";
    let a = hashes("private", "before", &[], &[("T.scala", before)]);
    let b = hashes("private", "after", &[], &[("T.scala", after)]);
    let (a, b) = (class(&a, "h.T", "trait"), class(&b, "h.T", "trait"));
    assert_ne!(a.private, b.private);
    assert_eq!((&a.shell, &a.names), (&b.shell, &b.names));
}

#[test]
fn gives_the_same_hashes_in_a_full_and_a_subset_compile() {
    let a = "package s\nsealed trait Shape\ncase class Circle(r: Int) extends Shape\n\
             class A:\n  def f(x: Int): Int = x + 1\n  inline def g(x: Int): Int = x * 2\n";
    let b =
        "package s\nclass B extends A:\n  def h(s: Shape): Int = s match\n    case Circle(r) => g(f(r))\n";
    let full = hashes("subset", "full", &[], &[("A.scala", a), ("B.scala", b)]);
    let subset = hashes("subset", "subset", &["full"], &[("B.scala", b)]);
    assert_eq!(class(&full, "s.B", "class"), class(&subset, "s.B", "class"));
    let alone = hashes("subset", "alone", &[], &[("A.scala", a)]);
    for (name, kind) in
        [("s.A", "class"), ("s.Shape", "trait"), ("s.Circle", "class"), ("s.Circle", "object")]
    {
        assert_eq!(class(&full, name, kind), class(&alone, name, kind), "{kind} {name}");
    }
}

#[test]
fn keeps_the_hash_of_an_inherited_repeated_parameter_beside_other_files() {
    let library = "package lib\ntrait L:\n  private def hidden(xs: String*): Unit = ()\n  \
                   inline def go(s: String): Unit = hidden(s)\n";
    hashes("repeated", "lib", &[], &[("L.scala", library)]);
    let user = ("C.scala", "package h\nclass C extends lib.L\n");
    let caller = ("U.scala", "package h\nobject U:\n  def u(xs: Int*): Int = xs.size\n");
    let alone = hashes("repeated", "alone", &["lib"], &[user]);
    let beside = hashes("repeated", "beside", &["lib"], &[user, caller]);
    let (alone, beside) = (class(&alone, "h.C", "class"), class(&beside, "h.C", "class"));
    let accessor = |h: &Hashes| h.names.keys().filter(|(name, _)| name.contains("inline$hidden")).count();
    assert_eq!(accessor(alone), 1, "{alone:?}");
    assert_eq!(alone, beside);
}
