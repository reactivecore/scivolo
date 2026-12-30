//! Macro arguments with lambdas and with code of a library's inline methods, the macros compiled in
//! the same run and before.

use std::path::Path;
use std::process::{Command, Output};

/// Defines a macro that splices its by-name argument and its other argument into one call.
const PROXY: &str = "import scala.quoted.*
def proxy[A](value: => A)(other: A): A = value
object M:
  def impl[A: Type](v: Expr[A])(o: Expr[A])(using Quotes): Expr[A] = '{ proxy[A]($v)($o) }
  inline def smart[A](inline value: => A)(inline other: A): A = ${ impl('value)('other) }
";

/// Calls the macro of [`PROXY`] in a lambda in a by-name argument, with lambdas that capture the
/// lambda's parameter in both arguments.
const PROXY_USE: &str = "def byName[A](x: => A): A = x
def one(f: Int => List[Int]): List[Int] = f(1)
@main def run(): Unit =
  println(byName { one { n => M.smart(Nil)(List(1).map(x => x + n)) } })
  println(byName { one { n => M.smart(List(1).map(x => x + n))(Nil) } })
";

/// Defines inline methods and a macro giving the source file and offsets of its argument.
const POSITION: &str = "import scala.quoted.*
object L { inline def attempt(inline code: => Int): Int = try code + 1 catch { case t: Throwable => 0 } }
object P:
  def impl(v: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    def body(t: Term): Term = t match
      case Inlined(_, _, e) => body(e)
      case Typed(e, _) => body(e)
      case e => e
    val p = body(v.asTerm).pos
    Expr(s\"${p.sourceFile.name} ${p.start} ${p.end}\")
  inline def where(inline v: Int): String = ${ impl('v) }
";

/// Runs scivolo-jvm on `files` of `dir` into its directory `out`, with `cp` on the class path.
fn compile(dir: &Path, out: &str, cp: &str, files: &[&str]) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.current_dir(dir).args(["--no-javac", "--cp", cp, "-d", out]).args(files);
    run.output().expect("scivolo-jvm runs")
}

/// `compile`, which must accept the files.
fn compiles(dir: &Path, out: &str, cp: &str, files: &[&str]) {
    let run = compile(dir, out, cp, files);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// What `run` of the classes in `classes` of `dir` prints.
fn printed(dir: &Path, classes: &[&str]) -> String {
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs/scala-library-3.9.0.jar");
    let mut classpath: Vec<String> = classes.iter().map(|c| dir.join(c).display().to_string()).collect();
    classpath.push(library.display().to_string());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath.join(":"), "run"]).output();
    let run = run.expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8(run.stdout).expect("UTF-8")
}

/// Compiles library `Lib.scala` of text `lib` and `Use.scala` of text `code` in one run and in two:
/// `run` prints `expected` in both.
fn prints_in_one_run_and_two(name: &str, lib: &str, code: &str, expected: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test/inlined-arguments").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for out in ["one", "lib", "use"] {
        std::fs::create_dir_all(dir.join(out)).expect("a test directory");
    }
    std::fs::write(dir.join("Lib.scala"), lib).expect("Lib.scala");
    std::fs::write(dir.join("Use.scala"), code).expect("Use.scala");

    compiles(&dir, "one", "one", &["Lib.scala", "Use.scala"]);
    assert_eq!(printed(&dir, &["one"]), expected, "{name} in one run");
    compiles(&dir, "lib", "lib", &["Lib.scala"]);
    compiles(&dir, "use", "lib", &["Use.scala"]);
    assert_eq!(printed(&dir, &["use", "lib"]), expected, "{name} in two runs");
}

/// A lambda in a macro's argument belongs to the definition around the macro's call and captures
/// its parameter, also where a by-name argument holds the call; dotty prints the same (#1390).
#[test]
fn lambdas_in_macro_arguments_capture_the_parameters_around_the_call() {
    prints_in_one_run_and_two("lambdas", PROXY, PROXY_USE, "List()\nList(2)\n");
}

/// A tree that an inline method of a library gave a macro's argument has the position in the
/// library's source, as with dotty (#1392).
#[test]
fn code_of_inline_methods_in_macro_arguments_keeps_its_source() {
    let code = "@main def run(): Unit = println(P.where(L.attempt(1)))\n";
    prints_in_one_run_and_two("positions", POSITION, code, "Lib.scala 80 125\n");
}

/// Defines location macros and macros that put a quoted call of them in an `Inlined` tree of their
/// argument.
const REPLACED: &str = r#"import scala.quoted.*
object Loc:
  def show(using Quotes)(p: quotes.reflect.Position) =
    s"${p.sourceFile.name}:${p.startLine}:${p.startColumn}:${p.start}-${p.end}"
  inline def at: String = ${ atImpl }
  def atImpl(using Quotes): Expr[String] = Expr(show(quotes.reflect.Position.ofMacroExpansion))
  inline def via: String = "via " + at
  inline def arg(inline x: Any): String = ${ argImpl('x) }
  def argImpl(x: Expr[Any])(using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(show(x.asTerm.pos) + " in " + show(Position.ofMacroExpansion))
case class Line(file: String, line: Int)
object Line:
  inline given here: Line = ${ hereImpl }
  def hereImpl(using Quotes): Expr[Line] =
    val p = quotes.reflect.Position.ofMacroExpansion
    '{ Line(${ Expr(p.sourceFile.name) }, ${ Expr(p.startLine + 1) }) }
def line(using l: Line): Line = l
object In:
  def replaced(using Quotes)(x: Expr[Any], by: Expr[String]): Expr[String] =
    import quotes.reflect.*
    x.asTerm match { case Inlined(call, defs, _) => Inlined(call, defs, by.asTerm).asExprOf[String] }
  inline def call(inline x: Int): String = ${ callImpl('x) }
  def callImpl(x: Expr[Int])(using Quotes): Expr[String] = replaced(x, '{ Loc.at })
  inline def method(inline x: Int): String = ${ methodImpl('x) }
  def methodImpl(x: Expr[Int])(using Quotes): Expr[String] = replaced(x, '{ Loc.via + " " + Loc.at })
  inline def outer(inline x: Int): String = "outer " + call(x)
  transparent inline def early(inline x: Int): String = ${ callImpl('x) }
  inline def stripped(inline x: Int): String = ${ strippedImpl('x) }
  def strippedImpl(x: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val at = '{ Loc.at }.asTerm match { case Inlined(_, _, t) => t }
    replaced(x, at.asExprOf[String])
  inline def both(inline x: String): String = ${ bothImpl('x) }
  def bothImpl(x: Expr[String])(using Quotes): Expr[String] =
    '{ $x + " " + Loc.at + " " + ${ replaced(x, '{ Loc.at }) } }
  inline def filled(inline x: Int): String = ${ filledImpl('x) }
  def filledImpl(x: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    x.asTerm match { case Inlined(_, _, t) => replaced(x, '{ Loc.arg(${ t.asExpr }) }) }
  inline def lines(inline x: Int): String = ${ linesImpl('x) }
  def linesImpl(x: Expr[Int])(using Quotes): Expr[String] =
    '{ ${ replaced(x, '{ line.toString }) } + line }
"#;

/// A macro called in a quote that another macro puts in an `Inlined` tree of its argument has the
/// quote's position, elsewhere in the quote that of the outermost call, as with dotty (#1468).
#[test]
fn macro_calls_in_a_replaced_argument_have_the_position_of_their_quote() {
    let code = "@main def run(): Unit =
  println(In.call(1))
  println(In.method(1))
  println(In.outer(1))
  println(In.early(1))
  println(In.stripped(1))
  println(In.both(Loc.at))
  println(In.filled(1))
  println(In.lines(1))
";
    let expected = "Lib.scala:23:74:1210-1216
via Lib.scala:25:76:1361-1383 Lib.scala:25:76:1361-1383
outer Use.scala:3:10:80-91
Lib.scala:23:74:1210-1216
Lib.scala:31:16:1700-1706
Use.scala:6:18:160-166 Use.scala:6:10:152-167 Lib.scala:35:51:1967-1973
Lib.scala:39:72:2207-2215 in Lib.scala:39:61:2196-2218
Line(Lib.scala,43)Line(Use.scala,9)
";
    prints_in_one_run_and_two("replaced", REPLACED, code, expected);
}

/// Defines macros, transparent and not, that put a quote with a macro call and a call of
/// `summonInline` in an `Inlined` tree of their argument.
const REPLACED_EARLY: &str = r#"import scala.quoted.*
import scala.compiletime.*
trait Name[A] { def name: String }
object Name { given i: Name[Int] = new Name[Int] { def name = "int" }; given s: Name[String] = new Name[String] { def name = "string" } }
object Loc {
  inline def at: String = ${ atImpl }
  def atImpl(using Quotes): Expr[String] = { val p = quotes.reflect.Position.ofMacroExpansion; Expr(p.sourceFile.name + ":" + p.startLine) }
}
object In {
  inline def named[A]: String = summonInline[Name[A]].name
  transparent inline def early(inline x: Any): Any = ${ earlyImpl('x) }
  def earlyImpl(x: Expr[Any])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    x.asTerm match { case Inlined(a, b, e) => Inlined(a, b, '{ In.named[Int] + ${ e.asExpr } + Loc.at }.asTerm).asExpr }
  }
  inline def late(inline x: Any): Any = ${ earlyImpl('x) }
  transparent inline def vals(inline x: Any): Any = ${ valsImpl('x) }
  def valsImpl(x: Expr[Any])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    x.asTerm match { case Inlined(a, b, Block(ss, e)) => Inlined(a, b, Block(ss, '{ In.named[Int] + ${ e.asExpr } }.asTerm)).asExpr }
  }
}
"#;

/// Calls the macros of [`REPLACED_EARLY`], also on their own results and near local givens.
const REPLACED_EARLY_USE: &str = r#"transparent inline def id(inline a: Any): Any = a
inline def both(inline x: Any): String = "both " + In.early(x) + In.named[String]
class C { given n: Name[Int] = new Name[Int] { def name = "class" }; val v = In.early(2) }
@main def run(): Unit =
  println(In.early(1))
  println(In.late(1))
  println(In.early(
    id(
      Loc.at)))
  println(In.early(
    In.early(1)))
  println(In.early(In.named[String]))
  println(In.vals { val a = 1; In.named[String] + a })
  println(both(In.named[Int]))
  println(new C().v)
  given Name[Int] = new Name[Int] { def name = "local" }
  println(In.early(In.named[Int]))
"#;

/// Calls in a quote that a transparent macro puts in an `Inlined` tree of its argument keep their
/// position there and search givens at the macro's call, and those in an argument that an inline
/// method gave keep the argument's, as with dotty (#1468).
#[test]
fn calls_in_an_argument_replaced_by_a_transparent_macro_expand_at_their_place() {
    let expected = "local1Lib.scala:13
local1Lib.scala:13
localUse.scala:8Lib.scala:13
locallocal1Lib.scala:13Lib.scala:13
localstringLib.scala:13
localstring1
both locallocalUse.scala:13string
class2Lib.scala:13
locallocalLib.scala:13
";
    prints_in_one_run_and_two("replaced-early", REPLACED_EARLY, REPLACED_EARLY_USE, expected);
}

/// Defines a transparent macro method of a class that selects a member of the class's value, and a
/// macro that lists the `Inlined` trees of its argument, those of a call and those of none.
const COUNTED_INLINED: &str = r#"import scala.quoted.*

case class Wrapper[A](inner: A) {
  transparent inline def member(inline name: String): Any = ${ Mac.memberImpl('inner, 'name) }
}

object Mac {
  def memberImpl[A: Type](inner: Expr[A], name: Expr[String])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    Select.unique(inner.asTerm, name.valueOrAbort).asExpr
  }

  inline def calls(inline x: Any): String = ${ callsImpl('x) }
  def callsImpl(x: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val found = new TreeAccumulator[List[String]] {
      def foldTree(found: List[String], t: Tree)(owner: Symbol): List[String] = t match {
        case Inlined(call, _, _) => foldOverTree(found :+ call.fold("none")(_ => "call"), t)(owner)
        case _ => foldOverTree(found, t)(owner)
      }
    }
    Expr(found.foldTree(Nil, x.asTerm)(Symbol.spliceOwner).mkString(" "))
  }
}
"#;

/// Lists the `Inlined` trees of a call of the transparent macro of [`COUNTED_INLINED`].
const COUNTED_INLINED_USE: &str = r#"@main def run(): Unit = {
  val w = Wrapper(Option(1))
  println(Mac.calls(w.member("isEmpty")))
}
"#;

/// A macro's result keeps no `Inlined` tree of an argument outside every inline call, as with dotty.
#[test]
fn macro_results_have_the_inlined_trees_of_dotty() {
    prints_in_one_run_and_two("counted-inlined", COUNTED_INLINED, COUNTED_INLINED_USE, "none call none\n");
}

/// Defines a macro that applies `Select.overloaded` to the parts of its argument, and one that names
/// the arguments of a call.
const OVERLOADED: &str = r#"import scala.quoted.*
object Lib:
  def bare(using Quotes)(t: quotes.reflect.Term): quotes.reflect.Term =
    import quotes.reflect.*
    t match
      case Inlined(_, Nil, u) => bare(u)
      case Typed(u, _) => bare(u)
      case u => u
  inline def rebuild[T](inline x: T): T = ${ rebuildImpl('x) }
  def rebuildImpl[T: Type](x: Expr[T])(using Quotes): Expr[T] =
    import quotes.reflect.*
    bare(x.asTerm) match
      case Apply(Select(q, n), args) => Select.overloaded(q, n, Nil, args).asExprOf[T]
      case Apply(TypeApply(Select(q, n), ts), args) => Select.overloaded(q, n, ts.map(_.tpe), args).asExprOf[T]
  /** Calls `f` of `q` with `args` named by the words of `names`, `_` for none. */
  inline def f(inline q: Any, inline names: String)(inline args: Any*): Any = ${ fImpl('q, 'names, 'args) }
  def fImpl(q: Expr[Any], names: Expr[String], args: Expr[Seq[Any]])(using Quotes): Expr[Any] =
    import quotes.reflect.*
    val Varargs(as) = args: @unchecked
    val named = as.toList.zip(names.valueOrAbort.split(" ")).map: (a, n) =>
      if n == "_" then bare(a.asTerm) else NamedArg(n, bare(a.asTerm))
    Select.overloaded(bare(q.asTerm), "f", Nil, named).asExpr
"#;

/// Calls overloaded methods by [`OVERLOADED`] with arguments out of order, with default arguments,
/// of alternatives told apart by a name, by a default argument, and by what they inherit.
const OVERLOADED_USE: &str = r#"final case class Foo(bar: Int, otherField: Boolean, s: String = "s")
object Foo { def apply(v: Boolean): Foo = Foo(7, v) }
def p(s: String, i: Int): Int = { print(s"$s "); i }
object O:
  def f(a: Int, b: Int, c: Int = p("default", 9)): String = s"abc $a $b $c"
  def f(a: Int, d: String): String = s"ad $a $d"
  def f(b: String): String = s"b $b"
object D { def f(a: Int): String = "one"; def f(a: Int, b: Int = 2): String = "two" }
object A { def f(a: Any): String = "any"; def f(b: String): String = "string" }
object N { def f(a: => Int, b: Int): String = { print("in "); s"$a $a $b" }; def f(b: String): String = b }
trait T { def f(a: Int, b: Int = 4): String }
object I extends T { def f(a: Int, b: Int): String = s"$a $b"; def f(s: String): String = s }
class P { def f(a: Int, b: Int): String = "P" }
class Q extends P { def f(a: Int, c: Int, d: Int = 1): String = "Q" }
object G { def f[X](a: X, b: List[X]): String = s"$a $b"; def f(b: String): String = b }
@main def run(): Unit =
  println(Lib.rebuild(Foo(1, otherField = true)))
  println(Lib.f(O, "c b a")(p("c", 1), p("b", 2), p("a", 3)))
  println(Lib.f(O, "b a")(p("b", 2), p("a", 3)))
  println(Lib.f(O, "_ d")(1, "x"))
  println(Lib.f(O, "a _")(1, 2))
  println(Lib.f(D, "a")(1))
  println((Lib.f(A, "a")("x"), Lib.f(A, "b")("x"), Lib.f(A, "_")("x")))
  println(Lib.f(N, "b a")(p("b", 1), p("a", 2)))
  println(Lib.f(I, "a")(1))
  println((Lib.f(new Q, "a b")(1, 2), Lib.f(new Q, "a c")(1, 2), Lib.f(new Q, "_ _")(1, 2)))
  println(Lib.rebuild(G.f[Int](a = 1, b = List(2))))
"#;

/// `Select.overloaded` takes named arguments: in the order of the parameters, evaluated in their
/// own, for the alternative dotty chooses (#1470).
#[test]
fn overloaded_methods_take_named_arguments() {
    let expected = "Foo(1,true,s)
c b a abc 3 2 1
b a default abc 3 2 9
ad 1 x
default abc 1 2 9
one
(any,string,string)
b in a a 2 2 1
1 4
(P,Q,P)
1 List(2)
";
    prints_in_one_run_and_two("overloaded", OVERLOADED, OVERLOADED_USE, expected);
}

/// `Select.overloaded` takes the alternative dotty's typer chooses for varargs, wider numbers,
/// defaults, by-name, polymorphic and curried methods, function values and an expected type.
#[test]
fn overloaded_calls_choose_as_the_typer() {
    let lib = include_str!("overloaded_calls/Lib.scala");
    let code = include_str!("overloaded_calls/Use.scala");
    prints_in_one_run_and_two("overloaded-calls", lib, code, include_str!("overloaded_calls/Use.check"));
}

/// An inline call in a block that a transparent macro takes apart searches in the scopes of the
/// block it builds: the givens copied, added and dropped, imported and of a class (#1478).
#[test]
fn calls_in_a_rebuilt_block_find_its_givens() {
    let lib = include_str!("rebuilt_blocks/GivensLib.scala");
    let code = include_str!("rebuilt_blocks/Givens.scala");
    prints_in_one_run_and_two("rebuilt-givens", lib, code, include_str!("rebuilt_blocks/Givens.check"));

    let lib = include_str!("rebuilt_blocks/ValuesLib.scala");
    let code = include_str!("rebuilt_blocks/Values.scala");
    prints_in_one_run_and_two("rebuilt-values", lib, code, include_str!("rebuilt_blocks/Values.check"));

    // The macros called by inline methods and with arguments that call them.
    let lib = include_str!("rebuilt_blocks/InlineLib.scala");
    let code = include_str!("rebuilt_blocks/Inline.scala");
    prints_in_one_run_and_two("rebuilt-inline", lib, code, include_str!("rebuilt_blocks/Inline.check"));

    // Context function arguments, whose parameter the expansion replaces, and arguments by value.
    let lib = include_str!("rebuilt_blocks/ContextsLib.scala");
    let code = include_str!("rebuilt_blocks/Contexts.scala");
    prints_in_one_run_and_two("rebuilt-contexts", lib, code, include_str!("rebuilt_blocks/Contexts.check"));
}

/// The definitions of an argument a macro puts into a statement or a parent of a class get the
/// owner the typer gives them there (#1464).
#[test]
fn definitions_moved_into_class_statements_belong_to_the_class() {
    let lib = include_str!("rebuilt_blocks/StatementsLib.scala");
    let code = include_str!("rebuilt_blocks/Statements.scala");
    prints_in_one_run_and_two("class-statements", lib, code, include_str!("rebuilt_blocks/Statements.check"));
}

/// The definitions of an argument a macro puts into another definition by `underlyingArgument` get
/// symbols of that place (#1464), also those dotty crashes on (upstream bug 212).
#[test]
fn definitions_of_an_underlying_argument_are_copied() {
    let lib = include_str!("rebuilt_blocks/TakenLib.scala");
    let code = include_str!("rebuilt_blocks/Taken.scala");
    prints_in_one_run_and_two("taken-definitions", lib, code, include_str!("rebuilt_blocks/Taken.check"));

    let code = "def t(i: Int): Int = { print(s\"$i \"); i }
@main def run(): Unit =
  println(M.opVal { lazy val a = t(6); a + a })
  println(M.gVal { given Int = t(6); summon[Int] })
  println(M.opName { val a = t(6); a + a })
  println(M.opVal(M.opVal { val a = t(1); a + a }))
  println(List(1, 2).map(i => M.opVal { val a = t(i); a + a }))
";
    let expected = "6 6 24\n6 6 12\n6 24\n1 1 1 1 8\n1 1 2 2 List(4, 8)\n";
    prints_in_one_run_and_two("taken-lazy-definitions", lib, code, expected);
}

/// The functions in a value a macro makes, its own and those of its argument, keep the owner of the
/// call, which names their methods; a repeated argument too (#1464).
#[test]
fn functions_in_made_values_belong_to_the_method_around_the_call() {
    let lib = include_str!("rebuilt_blocks/OwnersLib.scala");
    let code = include_str!("rebuilt_blocks/Owners.scala");
    prints_in_one_run_and_two("owners", lib, code, include_str!("rebuilt_blocks/Owners.check"));
}

/// The full names of the definitions in an argument, of one the macro makes and of the splice's owner
/// have a part for each owner, the splice's too.
#[test]
fn full_names_in_macros_count_the_owner_of_the_splice() {
    let lib = include_str!("rebuilt_blocks/FullNamesLib.scala");
    let code = include_str!("rebuilt_blocks/FullNames.scala");
    prints_in_one_run_and_two("full-names", lib, code, include_str!("rebuilt_blocks/FullNames.check"));
}

/// An argument written in a quote or in an inline method has the offsets there and the file of the
/// outermost call, the tree in it the file of the quote, as in dotty (#1477).
#[test]
fn arguments_written_in_quotes_have_positions() {
    let lib = include_str!("quoted_arguments/Lib.scala");
    let code = include_str!("quoted_arguments/Use.scala");
    prints_in_one_run_and_two("quoted-arguments", lib, code, include_str!("quoted_arguments/Use.check"));

    // dotty gives an argument that fills a hole the offsets of the hole in the quote.
    let code = "@main def run(): Unit = println(Mac.splice(\"ab\".length))\n";
    prints_in_one_run_and_two("filled-arguments", lib, code, "Use.scala:43-54\n");
}

/// Defines inline givens whose expansions report errors and inline methods that check code.
const CHECKED: &str = r#"import scala.quoted.*
import scala.compiletime.error
import scala.compiletime.testing.{typeCheckErrors, typeChecks}
@scala.annotation.implicitNotFound("no NoInt for ${R}")
trait NoInt[R]
object NoInt:
  val any: NoInt[Any] = new NoInt[Any] {}
  inline given derived[R]: NoInt[R] = ${ impl[R] }
  def impl[R: Type](using Quotes): Expr[NoInt[R]] =
    import quotes.reflect.*
    if TypeRepr.of[R] =:= TypeRepr.of[Int] then report.errorAndAbort("R is Int")
    '{ NoInt.any.asInstanceOf[NoInt[R]] }
trait Low:
  given low[R]: Named[R] = new Named[R] { def name = "low" }
trait Named[R] { def name: String }
object Named extends Low:
  inline given high[R]: Named[R] = error("no high")
trait Two[R]
object Two:
  inline given a: Two[Int] = error("a")
  inline given b[R]: Two[R] = error("b")
object Lib:
  inline def errors(inline code: String): List[String] = typeCheckErrors(code).map(_.message)
  inline def checks(inline code: String): Boolean = typeChecks(code)
"#;

/// Checks code whose implicit searches meet the givens of [`CHECKED`], by its inline methods and
/// directly.
const CHECKED_USE: &str = r#"import scala.compiletime.testing.{typeCheckErrors, typeChecks}
import scala.util.NotGiven
def noInt[R: NoInt]: String = "a"
trait Dep[R]
object Dep { given dep[R](using NoInt[R]): Dep[R] = new Dep[R] {} }
def dep[R: Dep]: String = "d"
def two[R: Two]: String = "t"
def named[R](using n: Named[R]): String = n.name
def absent[R](using NotGiven[NoInt[R]]): String = "n"
def defaulted[R](using n: NoInt[R] = null): String = "d"
class Box[R](using NoInt[R])
@main def run(): Unit =
  println(Lib.errors("noInt[Int]"))
  println(Lib.errors("dep[Int]"))
  println(Lib.errors("two[Int]"))
  println(Lib.errors("noInt[String]"))
  println(typeCheckErrors("noInt[Int]").map(_.message))
  println((Lib.checks("noInt[Int]"), Lib.checks("noInt[String]"), Lib.checks("new Box[Int]()")))
  println((Lib.checks("named[Int]"), typeChecks("named[Int]")))
  println((Lib.checks("absent[Int]"), typeChecks("absent[Int]"), Lib.checks("absent[String]")))
  println((Lib.checks("defaulted[Int]"), typeChecks("defaulted[Int]")))
"#;

/// A given whose inline expansion reports an error fails the implicit search in code that an inline
/// method checks, but not in code checked directly: dotty expands it during the search only after
/// its typer (#1469).
#[test]
fn inline_givens_fail_the_searches_of_code_checked_in_inline_methods() {
    let expected = "List(no NoInt for Int.
I found:

    NoInt.derived[Int]

But given instance derived in object NoInt does not match type NoInt[Int].)
List(No given instance of type Dep[Int] was found for a context parameter of method dep.
I found:

    Dep.dep[Int](??? :NoInt[Int])

But given instance derived in object NoInt does not match type NoInt[Int].)
List(No given instance of type Two[Int] was found for a context parameter of method two.
I found:

    Two.b[Int]

But given instance b in object Two does not match type Two[Int].)
List()
List(R is Int)
(false,true,false)
(true,false)
(true,false,false)
(true,false)
";
    prints_in_one_run_and_two("checked", CHECKED, CHECKED_USE, expected);
}

/// Defines inline givens whose expansion depends on the scope of the search, checks code itself or
/// counts its runs, and inline methods that check code.
const SEARCHED: &str = r#"import scala.quoted.*
import scala.compiletime.{error, summonInline}
import scala.compiletime.testing.typeChecks
trait No[R]
object No:
  inline given no[R]: No[R] = ${ impl[R] }
  def impl[R: Type](using Quotes): Expr[No[R]] =
    import quotes.reflect.*
    if TypeRepr.of[R] =:= TypeRepr.of[Int] then report.errorAndAbort("no Int")
    '{ new No[R] {} }
trait X
trait W[T]
trait Low { given low[T]: W[T] = new W[T] {} }
object W extends Low { inline given high[T]: W[T] = { summonInline[X]; summonInline[No[T]]; error("high") } }
trait V
object V { inline given v: V = { summonInline[X]; null } }
trait Checks[T]
object Checks:
  inline given c[T]: Checks[T] = inline if typeChecks("summon[No[Int]]") then error("Int") else null
trait Again
object Again:
  inline given a: Again = inline if typeChecks("summon[Again]") then error("found") else null
trait Counted
object Counted:
  var runs = 0
  inline given c: Counted = ${ impl }
  def impl(using Quotes): Expr[Counted] = { runs += 1; '{ null } }
  inline def count: Int = ${ countImpl }
  def countImpl(using Quotes): Expr[Int] = Expr(runs)
object Lib:
  inline def checks(inline code: String): Boolean = typeChecks(code)
"#;

/// Checks code whose searches meet the givens of [`SEARCHED`] in several scopes, its conversions,
/// extension methods, overloads and comparisons.
const SEARCHED_USE: &str = r#"import scala.compiletime.error
import scala.compiletime.testing.typeChecks
import scala.language.implicitConversions
import scala.util.NotGiven
class A; class B(val s: String); class C
trait LowViews { given low: Conversion[A, B] = _ => B("low") }
object A extends LowViews { inline given high: Conversion[A, B] = error("high") }
object C { inline implicit def view(c: C): B = error("view") }
trait Show[T] { extension (t: T) def show: String }
trait LowShow { given low[T]: Show[T] = null }
object Show extends LowShow { inline given high[T]: Show[T] = error("high") }
def over(b: B): Int = 1
def over(i: Int): Int = 2
object E { def unapply(x: Int)(using No[Int]): Option[Int] = Some(x) }
object F { def unapply(x: Int)(using No[String]): Option[Int] = Some(x) }
class P; class Q
inline given CanEqual[P, Q] = error("not comparable")
@main def run(): Unit =
  println((Lib.checks("{ given X = null; summon[V] }"), Lib.checks("summon[V]"), Lib.checks("summon[W[String]]")))
  println((Lib.checks("summon[NotGiven[V]]; { given X = null; summon[V] }"), Lib.checks("{ given X = null; summon[V] }; summon[V]")))
  println((Lib.checks("summon[Checks[Int]]"), typeChecks("summon[Checks[Int]]"), Lib.checks("summon[Again]")))
  println((Lib.checks("summon[Counted]"), Counted.count, Lib.checks("summon[Counted]"), Counted.count))
  println((Lib.checks("val b: B = new A"), Lib.checks("(new A).s"), typeChecks("val b: B = new A"), Lib.checks("(new C).s")))
  println((Lib.checks("import Show.given; 1.show"), Lib.checks("import Show.high; 1.show")))
  println((Lib.checks("over(new A)"), Lib.checks("over(new B(\"\"))"), Lib.checks("over(1)")))
  println((Lib.checks("1 match { case E(x) => x }"), Lib.checks("1 match { case F(x) => x }")))
  println((Lib.checks("1 == \"\""), typeChecks("1 == \"\"")))
  locally { import scala.language.strictEquality; println((Lib.checks("new P == new Q"), Lib.checks("new Q == new P"))) }
"#;

/// The searches of code that an inline method checks expand each inline given in its own scope and
/// once, also as a conversion or for an extension method, and check that code again where the given
/// does; overloads take no conversions there and `==` needs no `CanEqual`, as with dotty (#1469).
#[test]
fn searches_of_code_checked_in_inline_methods_expand_givens_in_their_scope() {
    let expected = "(true,false,true)
(true,false)
(true,true,true)
(true,1,true,2)
(true,true,false,false)
(true,false)
(false,true,true)
(false,true)
(true,false)
(true,true)
";
    prints_in_one_run_and_two("searched", SEARCHED, SEARCHED_USE, expected);
}

/// Defines a class with an `implicitNotFound` message whose inline given fails for a type with a
/// member `qux`, as ZIO's `IsReloadable`, and an inline method that lists the errors of code.
const SERVICE: &str = r#"import scala.quoted.*
import scala.annotation.implicitNotFound
import scala.compiletime.testing.typeCheckErrors
@implicitNotFound("No service for ${S}.")
trait Service[S] { def of(s: S): S }
object Service:
  inline given derived[S]: Service[S] = ${ impl[S] }
  def impl[S: Type](using Quotes): Expr[Service[S]] =
    import quotes.reflect.*
    if TypeRepr.of[S].typeSymbol.methodMember("qux").nonEmpty then report.errorAndAbort("qux")
    '{ new Service[S] { def of(s: S): S = s } }
def service[S](using s: Service[S]): Service[S] = s
def like[S](s: S)(using Service[S]): S = s
@implicitNotFound("None for ${S}.") trait None[S]
def none[S](using n: None[S]): None[S] = n
class Ref[A](val a: A) { def map[B](f: A => B): Ref[B] = new Ref(f(a)) }
object Lib:
  inline def errors(inline code: String): String =
    typeCheckErrors(code).map(e => s"${e.kind} ${e.column}").mkString(", ")
"#;

/// Lists the errors of code whose text we may word otherwise than dotty.
const SERVICE_USE: &str = r#"object Outer { val total = 1 }
@main def run(): Unit =
  println(Lib.errors("trait Foo { def qux: Int }\nval s: Foo = null\nfor { ref <- new Ref(s) } yield service[Foo].of(ref)"))
  println(Lib.errors("trait Foo { def qux: Int }; val s: Foo = null; new Ref(s).map(like(_)); 1"))
  println(Lib.errors("trait Foo; service[Foo]; none[Foo]; none[List[Foo]]"))
  println(Lib.errors("class A { class B }; val a = new A; none[a.B]"))
  println(Lib.errors("prntln(1); Outer.totl; \"a\".lenght"))
  println(Lib.errors("trait Foo { def qux: Int }; val s: Foo = null; for { r <- new Ref(s); f = 1 } yield service[Foo].of(r)"))
"#;

/// The errors of checked code are listed with dotty's number, kinds and places also where their
/// text is our own, as for a missing given of a class local to that code (#1469).
#[test]
fn errors_of_checked_code_are_listed_where_their_text_is_ours() {
    let expected = "Typer 44
Typer 69
Typer 51, Typer 34
Typer 45
Typer 27, Typer 17, Typer 0
Typer 96
";
    prints_in_one_run_and_two("listed", SERVICE, SERVICE_USE, expected);
}

/// Code that the inline methods of two library files give an argument is refused where the file of
/// a tree is not known, never placed in the wrong file.
#[test]
fn code_of_several_library_files_has_no_position() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test/inlined-arguments/nested");
    let _ = std::fs::remove_dir_all(&dir);
    for out in ["lib", "use"] {
        std::fs::create_dir_all(dir.join(out)).expect("a test directory");
    }
    let outer = "object O { inline def both(inline x: Int): Int = L.attempt(x + 2) }\n";
    let code = "@main def run(): Unit = println(P.where(O.both(1)))\n";
    for (file, text) in [("Lib.scala", POSITION), ("Outer.scala", outer), ("Use.scala", code)] {
        std::fs::write(dir.join(file), text).expect("a source");
    }
    compiles(&dir, "lib", "lib", &["Lib.scala", "Outer.scala"]);
    let run = compile(&dir, "use", "lib", &["Use.scala"]);
    let err = String::from_utf8_lossy(&run.stderr);
    assert!(err.contains("a position outside the sources of the unit"), "{err}");
}
