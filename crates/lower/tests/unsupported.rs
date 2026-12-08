//! Sources the lowering cannot translate yet are refused, not translated wrongly: by the typer,
//! or by the lowering naming the construct.

use std::path::Path;
use syntax::source::SourceFile;
use tasty::Universe;

/// Each source and what the refusal names.
const CASES: &[(&str, &str)] = &[
    (
        "import scala.quoted.*\nobject Q { def g(x: Expr[Int])(using Quotes): Expr[Int] = x\n\
         def f(using Quotes): Expr[Int] = '{ class C { val v = 1; def k: Int = ${ g('{ this.v }) } }; 1 } }",
        "captured reference in a quote",
    ),
    (
        "import scala.quoted.*\nobject Q { def g(x: Expr[Int])(using Quotes): Expr[Int] = x\n\
         def f(using Quotes): Expr[Int] = '{ def m[T](x: T): Int = ${ g('{ val l = List(x); l.size }) }; 1 } }",
        "inferred types referring to a type of an outer quote",
    ),
    (
        "import scala.quoted.*\nobject Q { def f(using Quotes): Expr[Quotes ?=> Expr[Int]] = '{ (q: Quotes) ?=> '{ 1 } } }",
        "nested quotes",
    ),
    (
        "import scala.quoted.*\nobject Q { def f(using Quotes): Expr[Any] = '{ class C { private[C] val x = 1 }; new C } }",
        "quotes with a qualified private or protected definition",
    ),
    (
        "import scala.quoted.*\nobject Q { def f[T](using Quotes): Expr[Any] = '{ Option.empty[T] } }",
        "quotes referring to T of level 0 without a given Type",
    ),
    (
        "import scala.quoted.*\nobject Q { def f[T](x: Expr[List[T]])(using Quotes): Expr[Any] = '{ $x.headOption } }",
        "quotes referring to T of level 0 without a given Type",
    ),
    (
        "import scala.quoted.*\ntrait B { type T }\nobject Q { def f(b: B)(using Quotes): Expr[Any] = '{ Option.empty[b.T] } }",
        "quotes referring to b of level 0 without a given Type",
    ),
    (
        "object Q { def f(x: scala.quoted.Expr[Int]): Int = scala.quoted.runtime.Expr.splice(x) }",
        "reference to scala.quoted.runtime.Expr outside a quote or splice",
    ),
    (
        "object O { val v: Any = 1; def f(): Boolean = O.v.isInstanceOf[String | Int] }",
        "type tests of unions or intersections of paths other than names",
    ),
    (
        "object W\nclass V(val n: Int) extends AnyVal { def f(x: Any) = x match { case _: (this.type | W.type) => 1; case _ => 0 } }",
        "type tests of this.type of value classes",
    ),
    (
        "import scala.reflect.Selectable.reflectiveSelectable\nclass Outer { class In }\n\
         object O { val o = new Outer\n\
         def f(r: AnyRef { def single: o.type }, x: Any) = x match { case _: r.single.In => 1; case _ => 0 } }",
        "type tests of an inner class through this prefix",
    ),
    (
        "class V(val n: Int) extends AnyVal { def f(x: Any) = x.isInstanceOf[this.type] }",
        "type tests of this.type of value classes",
    ),
    (
        "class V(val n: Int) extends AnyVal { type S = this.type; def f(x: Any) = x match { case _: S => 1; case _ => 0 } }",
        "type tests of this.type of value classes",
    ),
    (
        "object O { inline def g(x: Any): Boolean = x.isInstanceOf[String & Singleton]; def f = g(\"a\") }",
        "type tests of singletons, Null or Nothing",
    ),
    (
        "object O { val v: Any = 1; def f[T]: Boolean = O.v.isInstanceOf[Array[Array[T]]] }",
        "type tests of generic arrays of arrays of paths other than names",
    ),
    ("object O { def f(): Boolean = ().isInstanceOf[Unit] }", "type tests of primitive values or of null"),
    (
        "object O { def f(x: Int): Nothing = x.asInstanceOf[Nothing] }",
        "casts between primitive values or to references",
    ),
    (
        "class U { val a: Unit = (); def f(x: Boolean): Unit = { if x then return a; () } }",
        "returns of Unit values of class members",
    ),
    (
        "final class Odd(s: String) { def lengthCompare(n: Int): Boolean = true; def length: Int = 1;\n\
         def apply(i: Int): Char = 'a'; def drop(n: Int): Seq[Char] = Nil; def toSeq: Seq[Char] = Nil }\n\
         object W { def unapplySeq(s: String): Odd = Odd(s) }\n\
         object O { def f(s: String) = s match { case W(a) => 1; case _ => 0 } }",
        "sequence matches whose `lengthCompare` is no `Int`",
    ),
    (
        "trait Tag\nobject E { def unapplySeq(x: Int): Option[Tag & Seq[Int]] = None }\n\
         object O { def f(x: Int): Int = x match { case E(a) => a; case _ => 0 } }",
        "sequence extractors of another result type",
    ),
    (
        "class M(val x: Int) extends AnyVal\nclass N(val x: Int) extends AnyVal\n\
         object O { def f(m: M) = m.asInstanceOf[N] }",
        "casts between value classes",
    ),
    (
        "class A { object B; val v: AnyRef = \"\"; class C { def f(x: Any) = x.isInstanceOf[B.type | v.type] } }",
        "type tests of paths through an enclosing instance",
    ),
    ("object O { def f: Tuple.Head[EmptyTuple] = ??? }", "ground match types in type trees"),
    (
        "object O { def f(k: Int) = { trait T { lazy val v = k }; new T {}.v } }",
        "lazy values of local traits capturing values",
    ),
    (
        "object O { def f(k: Int) = { trait T { def g[A]: Int = k }; new T {}.g[String] } }",
        "references to generic methods of local traits",
    ),
    (
        "trait U { def f: Int ?=> Int }; trait T { def f: Int ?=> Int = 1 }; class X extends U with T",
        "overriding methods with context function results flattened otherwise",
    ),
    (
        "object O { def f(k: Int) = { object L { object M { val v = k } }; L.M.v } }",
        "classes in local classes capturing values",
    ),
    (
        "import scala.reflect.Selectable.reflectiveSelectable\n\
         class Meter(val v: Double) extends AnyVal\n\
         object O { def f(h: { def g(x: Meter): Int }) = h.g(Meter(1.0)) }",
        "structural parameter of an array, value class or no class",
    ),
    (
        "import scala.reflect.Selectable.reflectiveSelectable\n\
         class Meter(val v: Double) extends AnyVal\n\
         object Opq { opaque type M = Meter; def m: M = Meter(2.0) }\n\
         object O { def f(h: { def g(x: Opq.M): Int }) = h.g(Opq.m) }",
        "structural parameter of an array, value class or no class",
    ),
    (
        "trait M { def m: Int }\n\
         object O { def f(v: Int): M = new M { def m = {\n\
         class Inner { def x = 1; def both = { def g() = { def h() = v; h() + x }; g() } }\n\
         new Inner().both } } }",
        "local functions using two enclosing instances",
    ),
    (
        "class A { val x: Int = scala.compiletime.uninitialized }",
        "`uninitialized` other than as a variable field's value",
    ),
    (
        "object O { def f() = { var y: Int = scala.compiletime.uninitialized; y } }",
        "`uninitialized` other than as a variable field's value",
    ),
    (
        "class Ex { def unapply(x: Int): Option[Int] = Some(x) }\n\
         object B { def unapplySeq(x: Int): Option[Seq[Int]] = None }\n\
         object O { given Conversion[B.type, Ex] = _ => Ex(); def f(x: Int) = x match { case B(v) => v; case _ => 0 } }",
        "unapply of an implicit view beside unapplySeq",
    ),
    (
        "class S\nobject S { @scala.annotation.static lazy val x: Int = 1 }\nobject O { def g = S.x }",
        "@static lazy values",
    ),
    (
        "class S\nobject S { val v = 1; @scala.annotation.static def f = this.v }\nobject O { def g = S.f }",
        "@static method needing its object",
    ),
    (
        "class S\nobject S { @scala.annotation.static def f = { def h = 1; h } }\nobject O { def g = S.f }",
        "defining local methods",
    ),
    (
        "class S(val x: Int) extends AnyVal\nobject S { @scala.annotation.static def f = 1 }\nobject O { def g = S.f }",
        "companion is a value class",
    ),
    (
        "class D { class E; object E { @scala.annotation.static def f = 1 } }\nobject O { def g = D().E.f }",
        "@static",
    ),
    (
        "import scala.language.experimental.namedTypeArguments\n\
         object O { def f[A, B](b: B): B = b; def g = f[A = List](1) }",
        "type argument of another kind",
    ),
    ("object O { def f(x: (a: Int, b: String) & (b: String, a: Int)): Int = x.a }", "member not found"),
    (
        "import scala.scalanative.unsafe.*\n@extern object libc { def f(x: CInt): CInt = x }",
        "methods in extern objects without an extern body",
    ),
    ("import scala.scalanative.unsafe.*\n@extern object libc { val x: CInt = extern }", "extern values"),
    (
        "import scala.scalanative.unsafe.*\n@extern object libc { var x: CInt = 1 }",
        "statements in an extern object",
    ),
    (
        "import scala.scalanative.unsafe.*\n@extern object libc { def printf(f: CString, xs: CVarArg*): CInt = extern }\n\
         object O { def g(xs: Seq[CVarArg]) = libc.printf(null, xs*) }",
        "variable arguments of an extern method not passed directly",
    ),
    (
        "import scala.scalanative.unsafe.*\n@extern object libc { def f(xs: CVarArg*)(y: CInt): CInt = extern }",
        "non-final variable arguments",
    ),
    ("import scala.scalanative.unsafe.*\nobject O { def f(x: CInt): CInt = extern }", "`extern` outside"),
    (
        "package scala.scalanative.probe\nimport scala.scalanative.unsafe.*\n\
         object O { val n = \"p\"; @resolvedAtLinktime(n) def p: Int = resolved }",
        "annotation @scala.scalanative.unsafe.resolvedAtLinktime without a string literal",
    ),
    (
        "import scala.scalanative.unsafe.*\n@extern object libc { def f(g: CFuncPtr): CInt = extern }",
        "extern methods of a `CFuncPtr`",
    ),
    (
        "import scala.scalanative.unsafe.*\nobject O { def f: CString = c\"a\\0\" }",
        "C string literal with an invalid escape",
    ),
    (
        "import scala.scalanative.runtime.Intrinsics\nclass C { val x = 1 }\nobject O { def f(c: C) = Intrinsics.classFieldRawPtr(c, \"x\") }",
        "the address of immutable field x",
    ),
    (
        "import scala.scalanative.unsafe.*\nobject O { def f(n: Int): CFuncPtr1[CInt, CInt] = (x: CInt) => x + n }",
        "a C function pointer to a lambda capturing values",
    ),
    (
        "import scala.scalanative.unsafe.*\nobject O { def g(n: Int): CString = c\"a$n\" }",
        "C string literal that is not one literal part",
    ),
    (
        "import scala.scalanative.meta.LinktimeInfo\nobject O { def f(b: Boolean): Int = if LinktimeInfo.isLinux && b then 1 else 2 }",
        "mixing link-time and run-time conditions",
    ),
    (
        "import scala.scalanative.unsafe.*\nobject O { @name(\"g\") def f = 1 }",
        "annotation @scala.scalanative.unsafe.name",
    ),
    (
        "import scala.scalanative.runtime.{Intrinsics, RawPtr}\n\
         object O { def f(): Int = { lazy val p: RawPtr = Intrinsics.castIntToRawPtr(0); Intrinsics.castRawPtrToInt(p) } }",
        "local lazy values of raw types",
    ),
    (
        "import scala.scalanative.unsafe.*\nobject O { final val m = \"m\"; @link(m) def f = 1 }",
        "annotation @scala.scalanative.unsafe.link without a string literal",
    ),
    (
        "import scala.reflect.Selectable.reflectiveSelectable\n\
         class B[T](var v: T) { def get: T = v; def set(x: T): Unit = v = x }\n\
         object O { def f(r: { def b: B[?] }) = r.b.set(r.b.get) }",
        "adaptation",
    ),
    ("trait T { def finalize(): String }", "abstract member overriding a concrete one"),
    ("class C { override def f = 1 }", "member overriding nothing"),
    ("class C { override type T = Int }", "member overriding nothing"),
    (
        "class A { def f(x: Int) = 1 }; class B extends A { override def f(x: String) = 2 }",
        "member overriding nothing",
    ),
    (
        "class A { def f(): Int = 1 }; class B extends A { override def f: Int = 2 }",
        "override changing empty parameter lists",
    ),
    (
        "class A { def f()(): Int = 1 }; class B extends A { override def f: Int = 2 }",
        "override changing empty parameter lists",
    ),
    (
        "trait T { def f: Int }; class C extends T { def f(): Int = 1 }",
        "override changing empty parameter lists",
    ),
    ("class A { val f: Int = 1 }; class B extends A { override def f(): Int = 2 }", "unstable member"),
    ("object O { def f(): Int = 1; def f: String = \"\" }", "double definition"),
    (
        "class A { def f(x: List[Int]) = 1 }; class B extends A { override def f(x: List[String]) = 2 }",
        "name clash between defined and inherited member",
    ),
    (
        "class A { def f(x: Int, y: Int) = 1 }; class B extends A { def f(x: Int)(y: Int) = 2 }",
        "name clash between defined and inherited member",
    ),
    (
        "trait A { def f[T](x: T) = 1 }; class B extends A { def f(x: Any) = 2 }",
        "name clash between defined and inherited member",
    ),
    (
        "import language.experimental.erasedDefinitions\n\
         object O { def f(erased b: Boolean) = 1; def g(x: Any) = f(x.isInstanceOf[String]) }",
        "argument of an erased parameter that is not pure",
    ),
    (
        "import language.experimental.erasedDefinitions\n\
         object O { erased val e: Int = { println(); 1 } }",
        "right-hand side of an erased value that is not pure",
    ),
    (
        "class D { def g(xs: Array[Int]): Int = 0; @annotation.varargs def g(xs: Int*): Int = 1 }",
        "a varargs forwarder conflicting with a member of its signature",
    ),
    (
        "object O { @annotation.compileTimeOnly(\"no\") def g: Int = 1; def h = g }",
        "reference to a @compileTimeOnly definition",
    ),
    (
        "object O { def f(@deprecatedName(\"y\") x: Int, y: Int) = x }",
        "parameter name equal to a deprecated name",
    ),
    (
        "class B(val n: Int); case class S(k: Int)\n\
         object O { implicit def v(b: B)(using s: S): Int = b.n * s.k\n\
         def h = { given S = S(10); f\"${B(3)}%d\" } }",
        "f interpolation arguments of an unknown implicit view",
    ),
    (
        "class B(val n: Int); case class S(k: Int)\n\
         object O { implicit def v(b: B)(using s: S): Int = b.n * s.k }\n\
         class C(using s: S) { import O.v; def h = f\"${B(3)}%d\" }",
        "f interpolation arguments of an unknown implicit view",
    ),
    (
        "class B(val n: Int)\n\
         object O { implicit def v(b: => B): Int = b.n; def h = f\"${B(3)}%d\" }",
        "f interpolation arguments of an unknown implicit view",
    ),
    (
        "import java.lang.invoke.MethodHandles\nclass C { @volatile var v = 1 }\n\
         object O { def h = MethodHandles.lookup().findStaticVarHandle(classOf[C], \"v\", classOf[Int]) }",
        "static `VarHandle` lookups",
    ),
    ("object O { def f(x: Int): Int = scala.scalanative.unsafe.externRedirect(x * 2) }", "`externRedirect`"),
    (
        "import scala.scalanative.runtime.Intrinsics.classFieldRawPtr\nclass H\n\
         object H { @annotation.static var n: Int = 7; def p = classFieldRawPtr(H, \"n\") }",
        "`classFieldRawPtr` of static field",
    ),
    (
        "import scala.scalanative.unsafe.*\nobject O { def f[T](using Tag[T]): Int = sizeOf[T] }",
        "`sizeOf` of a type whose layout is given by a `Tag`",
    ),
    (
        "import scala.scalanative.unsafe.*\nobject O { def f[T](using Tag[T]): Int = alignmentOf[CStruct2[Int, T]] }",
        "`alignmentOf` of a type whose layout is given by a `Tag`",
    ),
    (
        "import scala.scalanative.unsafe.*\nobject O { def f[T](using Tag[T]): Unit = stackalloc[T]() }",
        "`stackalloc` of a type whose layout is given by a `Tag`",
    ),
    (
        "package scala.scalanative.runtime\nimport scala.scalanative.memory.SafeZone\n\
         object SafeZoneAllocator { def allocate[T](sz: SafeZone, obj: T): T = intrinsic }\nclass P\n\
         object O { def f(z: SafeZone) = SafeZoneAllocator.allocate(z, new P: P) }",
        "`SafeZoneAllocator.allocate` of an expression that is not `new`",
    ),
    (
        "package scala.scalanative.runtime\nimport scala.scalanative.memory.SafeZone\n\
         object SafeZoneAllocator { def allocate[T](sz: SafeZone, obj: T): T = intrinsic }\nclass P\n\
         object O { def f(z: SafeZone, p: P) = SafeZoneAllocator.allocate(z, p) }",
        "`SafeZoneAllocator.allocate` of an expression that is not `new`",
    ),
];

#[test]
fn constructs_not_lowered_yet_are_refused() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let mut failures = Vec::new();
    for &(source, refusal) in CASES {
        let mut u = Universe::open(&jars).unwrap();
        let result = lower::compile(&mut u, &SourceFile::new("case.scala", source), &[]).map_err(|r| r.what);
        match result {
            Err(e) if e.starts_with("the typer does not support") => {}
            Err(e) if e.starts_with("the lowering does not support") && e.contains(refusal) => {}
            Err(e) => failures.push(format!("{source}: {e}")),
            Ok(_) => failures.push(format!("{source}: lowered")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn self_references_in_super_constructor_arguments_are_refused_where_dotty_rejects_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let lower = |source: &str| {
        let mut u = Universe::open(&jars).unwrap();
        lower::compile(&mut u, &SourceFile::new("case.scala", source), &[]).map(|_| ()).map_err(|r| r.what)
    };
    let base = "class Base(val s: String)\n";
    let rejected = [
        ("object S extends Base(S.toString)", "2:24"),
        ("object S extends Base(S.v) { val v = \"x\" }", "2:24"),
        ("object S extends Base(S.Inner.w) { object Inner { val w = \"w\" } }", "2:24"),
        (
            "import S.given\ntrait Show[A] { def show(a: A): String }\n\
             object S extends Base(summon[Show[String]].show(\"x\")) { given Show[String] = a => a }",
            "4:42",
        ),
        (
            "class Two(val a: String, val b: String)\nobject N extends Two(b = N.v, a = \"a\") { def v = \"v\" }",
            "3:27",
        ),
        (
            "import scala.reflect.ClassTag\nabstract class Bar[T](implicit val tag: ClassTag[T])\n\
             class Foo\nobject Foo extends Bar[Foo]",
            "5:27",
        ),
    ];
    for (source, at) in rejected {
        let got = lower(&format!("{base}{source}")).expect_err(source);
        let expected =
            format!("a self reference in a super constructor argument not declared by-name at {at}");
        assert!(got.contains(&expected), "{source}: {got}");
    }
    let accepted = [
        "class Lazy(s: => String)\nobject A extends Lazy(A.toString)",
        "class Fun(f: () => String)\nobject B extends Fun(() => B.name) { def name = \"b\" }",
        "class C(x: String) extends Base(x)",
        "object D extends Base(D2.k)\nobject D2 { val k = \"k\" }",
        "object E extends Base({ def f = \"e\"; f })",
        "class F(n: Int) extends Base(n.toString) { def this() = this(F.zero) }\nobject F { def zero = 0 }",
        "class Outer extends Base(\"o\") { class Inner extends Base(s) }",
        "class Q { def name: String = \"q\" }\n\
         class W(queue: Q | Null) extends Base(if (queue == null) null else queue.name)",
        "class Gen[T](val t: T)\nclass H[T <: AnyRef](value: T) extends Gen[T](value.asInstanceOf[T])",
        "abstract class Sub(val t: String) extends Base(t)\nclass K(u: String) extends Sub(u) { def this() = this(\"k\") }",
    ];
    for source in accepted {
        assert_eq!(lower(&format!("{base}{source}")), Ok(()), "{source}");
    }
}

#[test]
fn constructor_only_parameters_retained_as_fields_are_refused() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let lower = |source: &str| {
        let mut u = Universe::open(&jars).unwrap();
        lower::compile(&mut u, &SourceFile::new("case.scala", source), &[]).map(|_| ()).map_err(|r| r.what)
    };
    let base = "import annotation.constructorOnly\nclass Context\n";
    let rejected = [
        "class Test1()(implicit @constructorOnly ctx: Context) { def test1 = implicitly[Context] }",
        "class Test2()(@constructorOnly ctx: Context) { def test1 = ctx }",
        "class C(@constructorOnly s: String) { def g: Any => String = _ => s }",
    ];
    for source in rejected {
        let got = lower(&format!("{base}{source}")).expect_err(source);
        assert!(got.contains("a `@constructorOnly` parameter retained as a field"), "{source}: {got}");
    }
    let accepted = [
        "class Test3()(implicit @constructorOnly ctx: Context) { val foo = implicitly[Context] }",
        "class C(@constructorOnly s: String) { val g: Any => String = _ => s; println(s) }",
        "class D(@constructorOnly str: String) { val scream = Array.fill(10)(str + \"!\") }",
    ];
    for source in accepted {
        assert_eq!(lower(&format!("{base}{source}")), Ok(()), "{source}");
    }
}

#[test]
fn super_accessors_bound_to_values_or_other_types_are_refused() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let lower = |source: &str| {
        let mut u = Universe::open(&jars).unwrap();
        lower::compile(&mut u, &SourceFile::new("case.scala", source), &[]).map(|_| ()).map_err(|r| r.what)
    };
    let value = "trait A { def f: String }\ntrait B extends A { def f = \"B\" }\n\
                 trait C extends A { override val f = \"C\" }\ntrait E extends A, B { def d = super.f }\n";
    let types = "class X\nclass Y extends X\ntrait A[+T] { def foo: T = null.asInstanceOf[T] }\n\
                 trait B extends A[X] { override def foo: X = new X }\n\
                 trait C extends A[Y] { override def foo: Y = new Y; def superFoo: Y = super.foo }\n";
    let rejected = [
        (
            format!("{value}final class O1 extends B, C, E"),
            "a super call in a parent trait that binds to a value",
        ),
        (format!("{types}class Fail extends B with C"), "does not conform (E137)"),
    ];
    for (source, error) in &rejected {
        let got = lower(source).expect_err(source);
        assert!(got.contains(error), "{source}: {got}");
    }
    let accepted = [format!("{value}final class O3 extends B, E, C"), format!("{types}class Ok extends C")];
    for source in &accepted {
        assert_eq!(lower(source), Ok(()), "{source}");
    }
}
