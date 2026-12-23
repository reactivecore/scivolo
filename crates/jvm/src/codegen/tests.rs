//! The generator on a unit typed and lowered for the JVM: common superclasses and method code.

use super::Gen;
use super::body::Body;
use super::descriptors::method_descriptor;
use classfile::Pool;
use lower::{Backend, Lower};
use std::collections::HashMap;
use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::{SymbolId, Universe};
use typer::tpd::{TNodeId, Tree};

/// Runs `f` on the generator of unit `source` and its root; none without the library jars.
fn with_gen<R>(source: &str, f: impl FnOnce(&mut Gen, TNodeId) -> R) -> Option<R> {
    with_gen_options(&[], source, f)
}

/// Runs `f` as `with_gen` does, the unit compiled with compiler options `options`.
fn with_gen_options<R>(options: &[&str], source: &str, f: impl FnOnce(&mut Gen, TNodeId) -> R) -> Option<R> {
    with_gen_classfiles(None, options, source, f)
}

/// Runs `f` as `with_gen_options` does, the class files of the jars of indices `classfiles` read
/// as scivolo-jvm reads them.
fn with_gen_classfiles<R>(
    classfiles: Option<&[usize]>,
    options: &[&str],
    source: &str,
    f: impl FnOnce(&mut Gen, TNodeId) -> R,
) -> Option<R> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return None;
    }
    let mut u = Universe::open(&jars).expect("the library");
    if let Some(read) = classfiles {
        u.set_jdk(classfile::Jdk::default());
        u.use_java_classfiles(read).expect("the library's class files");
    }
    let generate = |l: &mut Lower, root, _| {
        let (out, lambdas, classes, tasty) = (Vec::new(), Vec::new(), HashMap::new(), HashMap::new());
        let jdk = classfile::Jdk::default();
        let mut g =
            Gen { l, out, lambdas, classes, tasty, jdk, zinc: false, enum_uses: None, tops: HashMap::new() };
        g.collect_classes(root);
        Ok(f(&mut g, root))
    };
    let sources = [SourceFile::new("t.scala", source)];
    let generated =
        lower::compile_units(&mut u, &sources, Config::from_options(options), None, (Backend::Jvm, generate));
    Some(generated.unwrap_or_else(|r| panic!("{}", r.what)).0)
}

/// Finds the class or the method with a body named `name` in the tree of `root`.
fn definition(g: &Gen, root: TNodeId, name: &str) -> TNodeId {
    let mut todo = vec![root];
    while let Some(t) = todo.pop() {
        let defines = matches!(g.l.tpd.tree(t), Tree::DefDef { rhs: Some(_), .. } | Tree::TypeDef { .. });
        if let Some(s) = g.l.tpd.sym(t).filter(|_| defines)
            && g.l.u.symbol(s).name == name
        {
            return t;
        }
        todo.extend(g.l.tpd.children(t));
    }
    panic!("no definition {name}")
}

/// Generates the code of instance method `name` alone, its parameters from slot 1.
fn code(g: &mut Gen, root: TNodeId, name: &str) -> Vec<u8> {
    code_in(g, root, name, &mut Pool::default())
}

/// Generates the code of instance method `name` as `code` does, its constants in `pool`.
fn code_in(g: &mut Gen, root: TNodeId, name: &str, pool: &mut Pool) -> Vec<u8> {
    with_body(g, root, name, pool, |b| b.code.bytes.clone())
}

/// The `LocalVariableTable` rows (start, length, slot) of instance method `name` as `code` makes it.
fn local_ranges(g: &mut Gen, root: TNodeId, name: &str) -> Vec<[u16; 3]> {
    let mut pool = Pool::default();
    let table = with_body(g, root, name, &mut pool, |b| {
        let names = vec![[0, 0]; b.code.local_var_names(&mut Pool::default()).len()];
        b.code.local_var_table(&names).unwrap_or_default()
    });
    let rows = table.get(2..).unwrap_or_default().chunks(10);
    rows.map(|r| [0, 2, 8].map(|i| u16::from_be_bytes([r[i], r[i + 1]]))).collect()
}

/// Runs `f` on the body of instance method `name` generated as `code` does, its constants in `pool`.
fn with_body<R>(g: &mut Gen, root: TNodeId, name: &str, pool: &mut Pool, f: impl FnOnce(&Body) -> R) -> R {
    let dd = definition(g, root, name);
    let Tree::DefDef { paramss, rhs: Some(rhs), .. } = *g.l.tpd.tree(dd) else {
        panic!("{name} has no body")
    };
    let sym = g.l.tpd.sym(dd).expect("a method's symbol");
    let desc = method_descriptor(g.l.u, sym);
    let params = g.l.tpd.clause_items(paramss).iter().flat_map(|&c| g.l.tpd.items(c));
    let params: Vec<SymbolId> = params.map(|&p| g.l.tpd.sym(p).expect("a parameter's symbol")).collect();
    let mut b = Body::new(pool, None, 1);
    b.method = Some(sym);
    assert!(b.bind_params(&params, &desc, 0), "{name}");
    let result = b.result.clone();
    g.method_body(&mut b, rhs, &result).unwrap_or_else(|e| panic!("{name}: {}", e.what));
    assert!(b.code.problem().is_none(), "{name}");
    f(&b)
}

const LONG_A: &str = "Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const LONG_B: &str = "Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

#[test]
fn tuples_specialize_only_to_classes_of_the_library() {
    let created = |classfiles: &[usize]| {
        with_gen_classfiles(Some(classfiles), &[], "class A { def f = (1, 2) }", |g, root| {
            let Tree::DefDef { rhs: Some(rhs), .. } = *g.l.tpd.tree(definition(g, root, "f")) else {
                panic!("f has no body")
            };
            let tpe = g.l.tpd.tpe(rhs);
            g.l.u.class_symbol(tpe).map(|c| g.l.u.full_name(c))
        })
    };
    let Some(published) = created(&[0]) else { return };
    assert_eq!(published.as_deref(), Some("scala.Tuple2$mcII$sp"));
    assert_eq!(created(&[]).flatten().as_deref(), Some("scala.Tuple2"));
}

#[test]
fn common_superclasses_as_the_jvm_sees_them() {
    let source = format!(
        "trait Shape\ntrait Round extends Shape\nclass Base\nclass Circle extends Base with Round
         class Square extends Base with Shape
         object {LONG_A} {{ object {LONG_B} {{ class Stem; class Left extends Stem; class Right extends Stem }} }}"
    );
    let compact = format!("{}$$$$9f4e73fea1176721c6b83decc107abd$$$${}", &LONG_A[..58], &LONG_B[60..]);
    with_gen(&source, |g, root| {
        let table = [
            ("Circle", "Square", "Base"),
            ("Circle", "Circle", "Circle"),
            ("Round", "Shape", "Shape"),
            ("Shape", "Round", "Shape"),
            ("Shape", "Circle", "Shape"),
            ("Circle", "Shape", "Shape"),
            ("Round", "Square", "java/lang/Object"),
            ("Square", "Round", "java/lang/Object"),
            ("Circle", "java/lang/String", "java/lang/Object"),
        ];
        for (a, b, lub) in table {
            assert_eq!(g.jvm_lub(a, b).as_deref(), Some(lub), "{a} {b}");
        }
        assert_eq!(g.jvm_lub("Circle", "NoSuchClass"), None);

        let [stem, left, right] = ["Stem", "Left", "Right"].map(|n| {
            let c = g.l.tpd.sym(definition(g, root, n)).expect("a class symbol");
            g.class_name(c)
        });
        assert_eq!(left, format!("{compact}$Left"));
        assert_eq!(g.jvm_lub(&left, &right), Some(stem));
        assert_eq!(
            g.jvm_lub(&left, &format!("{compact}$Stem")).as_deref(),
            Some(&*format!("{compact}$Stem"))
        );
    });
}

#[test]
fn conditions_loops_and_iinc_as_dotty_generates_them() {
    let source = "object Snippets {
        def loop(n: Int): Int = { var i = 0; while i < n do (if i < 5 then i += 1 else i += 2); i }
        def blockCond(x: Int): Int = if { val y = x; y > 0 } then 1 else 2
        def ifCond(a: Boolean, b: Boolean): Int = if (if a then b else false) then 1 else 2
        def isNull(s: String): Int = if s eq null then 1 else 2
        def notNull(s: String): Int = if null != s then 1 else 2
        def and(a: Int, b: Long): Boolean = a < 0 && b >= 0L
        def bump(x: Int): Int = { var y = x; y = y + 300; y = y - 1; y }
        def nan(d: Double): Int = if !(d < 0.0) then 1 else 2
    }";
    let table: [(&str, &[u8]); 8] = [
        (
            "loop",
            &[
                0x03, 0x3d, 0x1c, 0x1b, 0xa2, 0, 20, 0x1c, 0x08, 0xa2, 0, 9, 0x84, 2, 1, 0xa7, 0xff, 0xf3,
                0x84, 2, 2, 0xa7, 0xff, 0xed, 0x1c, 0xac,
            ],
        ),
        ("blockCond", &[0x1b, 0x3d, 0x1c, 0x03, 0xa4, 0, 5, 0x04, 0xac, 0x05, 0xac]),
        (
            "ifCond",
            &[0x1b, 0x99, 0, 10, 0x1c, 0x9a, 0, 10, 0xa7, 0, 9, 0x03, 0x99, 0, 5, 0x04, 0xac, 0x05, 0xac],
        ),
        ("isNull", &[0x2b, 0xc7, 0, 5, 0x04, 0xac, 0x05, 0xac]),
        ("notNull", &[0x2b, 0xc6, 0, 5, 0x04, 0xac, 0x05, 0xac]),
        ("and", &[0x1b, 0x03, 0xa2, 0, 13, 0x20, 0x09, 0x94, 0x9b, 0, 7, 0x04, 0xa7, 0, 4, 0x03, 0xac]),
        ("bump", &[0x1b, 0x3d, 0xc4, 0x84, 0, 2, 0x01, 0x2c, 0x84, 2, 0xff, 0x1c, 0xac]),
        ("nan", &[0x27, 0x0e, 0x98, 0x9b, 0, 5, 0x04, 0xac, 0x05, 0xac]),
    ];
    with_gen(source, |g, root| {
        for (name, bytes) in table {
            assert_eq!(code(g, root, name), bytes, "{name}");
        }
    });
}

#[test]
fn a_block_local_spans_the_athrow_after_the_block_value() {
    let source = "object Scopes {
        def first(n: Int): Int = {
          var i = 0
          while (i < n) { if (i > 2) { val k = i + 1; if (k > 5) return k else return 0 }; i += 1 }
          i
        }
    }";
    with_gen(source, |g, root| {
        let k = local_ranges(g, root, "first").into_iter().find(|r| r[2] == 3);
        assert_eq!(k, Some([16, 10, 3]));
    });
}

#[test]
fn the_unit_of_a_discarded_value_marks_no_line() {
    let source = "object Disc {\n  def plain(a: Array[Object]): Unit =\n    Iterator[Object](\"x\").copyToArray(a,\n      0, 1\n    )\n}";
    with_gen(source, |g, root| assert_eq!(lines(g, root, "plain"), [3, 4]));
}

#[test]
fn the_unit_of_an_erased_result_marks_no_line() {
    let source = "object Disc {\n  def spawn(f: => Unit): Unit = f\n  def call(g: String => Unit, p: String): Unit =\n    spawn {\n      g {\n        try p.trim()\n        catch {\n          case e: Exception => \"\"\n        }\n      }\n    }\n}";
    with_gen(source, |g, root| assert_eq!(lines(g, root, "call$$anonfun$1"), [5, 6, 8]));
}

#[test]
fn the_bound_arguments_of_quote_holes_are_synthetic_locals() {
    let source = "import scala.quoted.*
    object Holes {
        def g(e: Expr[Int])(using Quotes): Expr[Int] = e
        def applied(using Quotes): Expr[Int] = '{ val k = 3; ${ g('{ k + 1 }) } }
    }";
    with_gen(source, |g, root| {
        let mut todo = vec![root];
        let mut bound = Vec::new();
        while let Some(t) = todo.pop() {
            if let (Tree::ValDef { .. }, Some(s)) = (g.l.tpd.tree(t), g.l.tpd.sym(t))
                && g.l.u.symbol(s).name == "k$1"
            {
                bound.push(g.l.u.symbol(s).flags.has(tasty::tags::SYNTHETIC));
            }
            todo.extend(g.l.tpd.children(t));
        }
        assert_eq!(bound, [true]);
    });
}

#[test]
fn an_object_constructor_after_enum_cases_marks_only_its_line() {
    let source = "enum E:\n  case A\n  case B\n\nobject E:\n  def f = 1\n";
    with_gen(source, |g, root| {
        let template = g.l.tpd.class_template(definition(g, root, "E$")).expect("the object's template");
        let sym = g.l.tpd.sym(template.constr).expect("the constructor's symbol");
        let code = g.module_constructor_code(&mut Pool::default(), template.constr, sym);
        let (code, _) = code.unwrap_or_else(|e| panic!("{}", e.what));
        assert_eq!(table_lines(&code.line_table().unwrap_or_default()), [5]);
    });
}

/// The lines of the `LineNumberTable` of instance method `name` as `code` makes it.
fn lines(g: &mut Gen, root: TNodeId, name: &str) -> Vec<u16> {
    let mut pool = Pool::default();
    let table = with_body(g, root, name, &mut pool, |b| b.code.line_table().unwrap_or_default());
    table_lines(&table)
}

/// The lines of `LineNumberTable` attribute body `table`.
fn table_lines(table: &[u8]) -> Vec<u16> {
    table[2..].chunks(4).map(|r| u16::from_be_bytes([r[2], r[3]])).collect()
}

#[test]
fn explicit_nulls_test_a_pattern_against_a_typed_null() {
    let source = "object Patterns {
        def g(x: CharSequence | Null): Int = x match { case s: CharSequence => 1; case _ => 2 }
    }";
    let bytes = [0x2b, 0x4d, 0x2c, 0x01, 0xa5, 0, 7, 0x2c, 0x4e, 0x04, 0xac, 0x05, 0xac];
    with_gen_options(&["-Yexplicit-nulls"], source, |g, root| assert_eq!(code(g, root, "g"), bytes));
}

#[test]
fn inherited_java_fields_are_named_in_the_qualifier_class() {
    let source =
        "class In extends java.io.ByteArrayInputStream(Array[Byte]()) { def at(i: In): Int = i.pos }";
    with_gen(source, |g, root| {
        let mut pool = Pool::default();
        let code = code_in(g, root, "at", &mut pool);
        assert_eq!(code[..2], [0x2b, 0xb4]);
        let field = pool.member_parts(u16::from_be_bytes([code[2], code[3]]));
        assert_eq!(field, ("In".into(), "pos".into(), "I".into()));
    });
}

#[test]
fn a_clone_of_another_erased_result_is_called_on_the_qualifier_trait() {
    let source =
        "trait Cl[+C <: AnyRef] extends Cloneable { override def clone(): C = super.clone().asInstanceOf[C] }
        trait MO[C <: MO[C]] extends Cl[C] { override def clone(): C = this.asInstanceOf[C] }
        trait SMO[C <: MO[C]] extends MO[C] { def up: C = clone() }";
    with_gen(source, |g, root| {
        let mut pool = Pool::default();
        let code = code_in(g, root, "up", &mut pool);
        assert_eq!(code[..2], [0x2a, 0xb9]);
        let method = pool.member_parts(u16::from_be_bytes([code[2], code[3]]));
        assert_eq!(method, ("SMO".into(), "clone".into(), "()LMO;".into()));
    });
}

#[test]
#[should_panic(expected = "Object's protected method in a concrete trait method")]
fn a_trait_s_call_of_object_s_protected_clone_is_refused() {
    let source = "trait Copies extends Cloneable { def copy(): Object = clone() }";
    if with_gen(source, |g, root| code(g, root, "copy")).is_none() {
        panic!("Object's protected method in a concrete trait method: no library jars");
    }
}

#[test]
fn enumeration_values_keep_their_call_without_a_name() {
    let source = "object Color extends Enumeration { def up: Value = { val Up = Value(1); Up } }";
    let bytes = [0xb2, 0, 0, 0x04, 0xb6, 0, 0, 0x4c, 0x2b, 0xb0];
    with_gen(source, |g, root| {
        let mut code = code(g, root, "up");
        code[1..3].fill(0);
        code[5..7].fill(0);
        assert_eq!(code, bytes);
    });
}

#[test]
fn bottom_values_are_adapted_and_cast_as_dotty_does() {
    let source = "class Store { def get[X](k: String): X = null.asInstanceOf[X] }
    object Bottoms {
        def widened: Long = (??? : Int) + 1L
        def thrown(): Unit = try throw new IllegalStateException(\"t\") finally println(\"f\")
        def stored(f: () => Nothing): String = f() match { case _ => \"any\" }
        def labeled(s: Store): Unit = \"k\" match { case k: String => s.get(k) }
        def local(s: Store): Unit = { val x: Nothing = s.get[Nothing](\"k\"); x }
        def lazyThrow(): String = { lazy val b: String = throw new IllegalStateException(\"b\"); \"u\" }
        def n0: Null = null
        def nullCast(): String = n0.asInstanceOf[String]
        def nullElement(a: Array[Null]): Any = a(0)
        def nullLocal(a: Array[Null]): Null = { val n: Null = a(0); n }
        def objectArray: Any = new Array[Int](1)
        def objectReceiver: Int = new Array[Int](2).hashCode
        def mk[T](x: Any): T = x.asInstanceOf[T]
        def nullCall(x: Any): String = mk[Null & String](x)
        def genericNothing(s: Store): Unit = s.get[Nothing](\"k\")
        @annotation.tailrec def loop(n: Int): Int = if n == 0 then 0 else loop(n - 1)
    }";
    let after = |code: &[u8], op: u8, n: usize| {
        let at = code.iter().position(|&o| o == op).expect("the instruction");
        code[at..at + n].to_vec()
    };
    with_gen(source, |g, root| {
        assert_eq!(code(g, root, "widened")[6..], [0xbf, 0x0a, 0x61, 0xad]);
        assert!(code(g, root, "thrown").ends_with(&[0xbf, 0xb1]));
        assert_eq!(after(&code(g, root, "stored"), 0xc0, 4)[3], 0x4d);
        assert_eq!(after(&code(g, root, "labeled"), 0xc0, 5)[3..], [0xbf, 0xb1]);
        assert!(code(g, root, "local").ends_with(&[0x4d, 0x2c, 0xbf, 0xb1]));
        assert_eq!(after(&code(g, root, "b$lzyINIT1$1"), 0xbf, 2), [0xbf, 0xb6]);
        assert!(code(g, root, "nullCast").ends_with(&[0x57, 0x01, 0xb0]));
        assert_eq!(code(g, root, "nullElement"), [0x2b, 0x03, 0x32, 0x57, 0x01, 0xb0]);
        assert_eq!(code(g, root, "nullLocal"), [0x2b, 0x03, 0x32, 0x4d, 0x2c, 0xb0]);
        assert_eq!(code(g, root, "objectArray"), [0x04, 0xbc, 0x0a, 0xb0]);
        assert_eq!(code(g, root, "objectReceiver")[..4], [0x05, 0xbc, 0x0a, 0xb6]);
        assert_eq!(code(g, root, "nullCall")[7], 0xc0);
        assert!(code(g, root, "genericNothing").ends_with(&[0x57, 0xb1]));
        assert_eq!(code(g, root, "loop").iter().rev().nth(2), Some(&0xa7));
    });
}

#[test]
fn dead_code_after_a_nothing_call_keeps_its_stack() {
    let source = "object Nothings {
        def unimplemented: Int = ???
        def guarded(c: Boolean): Int = if (if c then true else ???) then 1 else 2
        def early(x: Int): Int = { if x > 0 then return 1; ??? }
    }";
    let call = [0xb2, 0, 0, 0xb6, 0, 0, 0xbf];
    let table: [(&str, Vec<u8>); 3] = [
        ("unimplemented", [&call[..], &[0xac]].concat()),
        (
            "guarded",
            [
                &[0x1b, 0x99, 0, 10, 0x04, 0x9a, 0, 16, 0xa7, 0, 15][..],
                &call,
                &[0x99, 0, 5, 0x04, 0xac, 0x05, 0xac],
            ]
            .concat(),
        ),
        ("early", [&[0x1b, 0x03, 0xa4, 0, 5, 0x04, 0xac][..], &call, &[0xac]].concat()),
    ];
    with_gen(source, |g, root| {
        for (name, bytes) in table {
            let mut code = code(g, root, name);
            let at = code.iter().position(|&op| op == 0xb2).expect("a getstatic");
            for i in [at + 1, at + 2, at + 4, at + 5] {
                code[i] = 0;
            }
            assert_eq!(code, bytes, "{name}");
        }
    });
}

#[test]
fn literals_tuples_and_module_bridges_as_dotty_optimizes_them() {
    let source = "import scala.runtime.BoxedUnit
    class Box { type T; def value: T = ??? }
    trait Shapes { val Circle: AnyRef }
    object ClassShapes extends Shapes { object Circle }
    object Literals {
        def iarray: IArray[Int] = IArray(1, 2)
        def either(c: Boolean): String | BoxedUnit = if c then BoxedUnit.UNIT else \"a\"
        def unions: Array[String | BoxedUnit] = Array(either(true), either(false))
        def boxed(n: Int): Box { type T = Int } = new Box { type T = Int }
        def refined = List(boxed(1), boxed(2))
        def first: Int = (8, 9)._1
        inline def cat(xs: String*): String = xs.mkString(\"-\")
        def spread(ss: Array[String]): String = cat(ss*)
    }";
    with_gen(source, |g, root| {
        assert_eq!(code(g, root, "iarray")[..3], [0x05, 0xbc, 0x0a]);
        assert_eq!(code(g, root, "unions")[..2], [0x05, 0xbd]);
        assert_eq!(code(g, root, "refined")[0], 0xbb);
        let first = code(g, root, "first");
        assert_eq!((first.len(), first[11]), (15, 0xb6));
        let spread = code(g, root, "spread");
        assert!(spread.contains(&0xb6) && !spread.contains(&0xb9), "{spread:x?}");
        let Tree::DefDef { rhs: Some(bridge), .. } = *g.l.tpd.tree(definition(g, root, "Circle")) else {
            panic!("Circle has no body")
        };
        let Tree::Block { stats, .. } = *g.l.tpd.tree(bridge) else { panic!("Circle selects no object") };
        let &[qualifier] = g.l.tpd.items(stats) else { panic!("Circle keeps no qualifier") };
        assert!(matches!(g.l.tpd.tree(qualifier), Tree::This { .. }));
    });
}

#[test]
fn type_check_errors_are_lists_cast_only_to_the_expected_type() {
    let source = "import scala.compiletime.testing.typeCheckErrors
    object Errors {
        def some: Any = typeCheckErrors(\"zork\")
        def none: Any = typeCheckErrors(\"1\")
    }";
    with_gen(source, |g, root| {
        let some = code(g, root, "some");
        assert_eq!([some[some.len() - 7], some[some.len() - 4]], [0xb7, 0xc0], "{some:x?}");
        let none = code(g, root, "none");
        assert_eq!([none.len(), none[0].into(), none[3].into()], [7, 0xb2, 0xc0], "{none:x?}");
    });
}

/// The sum mirror of a JDK enum, whose children dotty orders by the constants the run referred to
/// first, is refused in a unit after one that refers to a constant.
#[test]
fn a_jdk_enum_mirror_after_an_earlier_unit_is_refused() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if jars.iter().any(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "library jars missing: run `just fetch-libs`");
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    u.set_jdk(classfile::Jdk::default());
    let mut compile = |source: &str| {
        let sources = [SourceFile::new("t.scala", source)];
        let generate = (Backend::Jvm, |_: &mut Lower, _, _| Ok(()));
        lower::compile_units(&mut u, &sources, Config::from_options(&[]), None, generate).map(|_| ())
    };
    assert!(compile("object A:\n  val s = java.time.DayOfWeek.SUNDAY\n").is_ok());
    let mirror = "object B:\n  val f = java.time.DayOfWeek.FRIDAY\n  \
                  val m = summon[scala.deriving.Mirror.SumOf[java.time.DayOfWeek]]\n";
    let refused = compile(mirror).err().map(|r| r.what);
    assert!(refused.as_ref().is_some_and(|w| w.contains("Java enum after an earlier unit")), "{refused:?}");
}
