"""Families of implicit_cases.py about what a search leaves open: goals with type members of
arguments not settled yet, nested searches of types too unspecific, and quotes with types of level 0."""

# The line between the file of a case's macros and the file that calls them.
MACROS_ABOVE = "//// calls\n"

# The type classes searched, by the variance of their parameter.
VARIANCES = {"N": "", "C": "-", "P": "+"}
SETTLED = ["true", "1", '"a"', "List(true)", "Some(1)", "(1: Int | Boolean)", "(1: Any)", "Q()", "(Q(): P0)"]
GOALS = [("[A <: Boolean]", "A"), ("[A >: Int]", "A"), ("[A <: P0]", "A"), ("", "Boolean"), ("", "Boolean"), ("", "Int"),
         ("", "String"), ("[A]", "List[A]"), ("", "Option[Int]"), ("", "Q"), ("", "P0"), ("", "Int | Boolean")]
# Functions of an S whose types mention its St, and the methods that take each.
MEMBER_FUNCTIONS = {"fq": ["gf", "two", "same", "g3"], "fl": ["gf", "gl"], "fo": ["gf"], "fb": ["gf", "g3", "two"], "ff": ["gg"]}


def further_case(r, n):
    """A search whose goal has a type member of an argument, defined further only by the search
    itself."""
    cls = r.choice(list(VARIANCES))
    places = {p: [] for p in ["Lo", "N", "Outer"]}
    for i in range(r.randint(1, 4)):
        params, t = r.choice(GOALS)
        nested = r.random() < 0.3 and "A" in t
        head = f"given g{i}: " + (f"{params} => " if params else "") + (f"(e: {cls}[A]) => " if nested else "")
        text = f'"g{i}(" + e.n + ")"' if nested else f'"g{i}"'
        places[r.choice(["Lo", "N", "N", "Outer"])].append(f"{head}{cls}[{t}] = mk({text})")
    if r.random() < 0.8:
        places["Lo"].append(f'given low: [A] => {cls}[A] = mk("low")')
    body = lambda p: "; ".join(places[p])
    e = r.choice(SETTLED)
    s = r.choice([f"of({e})", f"of({e})", f"ofR({e})", "SB()", f"fw(of({e}))", f"ident(of({e}))", "s"])
    f = r.choice(list(MEMBER_FUNCTIONS))
    g = r.choice(MEMBER_FUNCTIONS[f])
    second = {"two": f", {f}(of({e}))", "same": f", null.asInstanceOf[{r.choice(['Boolean', 'Int'])}]"}.get(g, "")
    call = f"{g}({f}({s}){second})"
    query = r.choice([call, call, call, f"List(of({e})).map(s => {g}({f}(s){second.replace('of(' + e + ')', 's')})).toString"])
    return f"""package c{n}
class P0; class Q extends P0
trait {cls}[{VARIANCES[cls]}T] {{ def n: String }}
def mk[T](s: String): {cls}[T] = new {cls}[T] {{ def n = s }}
trait Lo {{ {body("Lo")} }}
object {cls} extends Lo {{ {body("N")} }}
class S {{ type St }}
type W[T] = S {{ type St = T }}
class SB extends S {{ type St = Boolean }}
def of[T](t: T): W[T] = new S {{ type St = T }}
def ofR[T](t: T): S {{ type St = T }} = new S {{ type St = T }}
def ident[T](t: T): T = t
def fq(s: S): (s.St => Int) = _ => 1
def fl(s: S): (List[s.St] => Int) = _ => 1
def fo(s: S): (Option[s.St] => Int) = _ => 1
def fb(s: S): (s.St => s.St) = x => x
def ff(s: S): ((s.St => Int) => Int) = _ => 1
def fw(s: S): W[s.St] = new S {{ type St = s.St }}
def gf[A, B](f: A => B)(using n: {cls}[A]): String = n.n
def gl[A, B](f: List[A] => B)(using n: {cls}[A]): String = n.n
def g3[A, B](f: A => B)(using n: {cls}[A], m: {cls}[B]): String = n.n + m.n
def gg[A, B](f: (A => B) => Int)(using n: {cls}[A]): String = n.n
def two[A, B](f: A => B, g: A => B)(using n: {cls}[A]): String = n.n
def same[A, B](f: A => B, a: A)(using n: {cls}[A]): String = n.n
object Outer {{ {body("Outer")}; val s = of({e}); def run: String = {query} }}
object Run {{ def run: String = Outer.run }}
"""


# What a candidate needs: a type left open, ambiguous, missing, found or too unspecific within.
NEEDS = ["B", "B", "B", "Two[B]", "Two[A]", "Two[Int]", "None0[A]", "U[A]", "U[B]", "NotGiven[B]", "NotGiven[Two[A]]",
         "NotGiven[None0[A]]", "A", "Any", "AnyRef", "Null"]


def needy(r, tag, view):
    """A given of T1, or a conversion to it of an X, whose nested search may fail or be too
    unspecific."""
    need = r.choice(NEEDS)
    default = r.choice(["", "", "", "", " = null"])
    clause = r.choice([f"(implicit b: {need}{default})", f"(using b: {need}{default})", f"(implicit b: => {need})"])
    clause = r.choice([clause, clause, clause, "", f"(using u: U[A], b: {need})"])
    if view:
        return f'implicit def {tag}[A, B](x: X[A]){clause}: T1[A] = mk("{tag}")'
    result = r.choice(["T1[A]", "T1[A]", "T1[A]", "T1[List[A]]", "T1[Int]"])
    return f'implicit def {tag}[A, B]{clause}: {result} = mk("{tag}")'


def unspecific_case(r, n):
    """A search among candidates whose nested searches are too unspecific, ambiguous or fail."""
    view = r.random() < 0.35
    places = {p: [] for p in ["Lo", "T1", "Outer", "Inner"]}
    for i in range(r.randint(1, 3)):
        places[r.choice(["Lo", "T1", "T1", "Outer", "Inner"])].append(needy(r, f"c{i}", view))
    if r.random() < 0.6:
        plain = 'implicit def low[A](x: X[A]): T1[A] = mk("low")' if view else 'implicit def low[A]: T1[A] = mk("low")'
        places[r.choice(["Lo", "Lo", "Outer"])].append(plain)
    body = lambda p: "; ".join(places[p])
    queries = (["X[Int]().name", "take(X[Int]())", "{ val x: T1[Int] = X[Int](); x.name }", "takeAny(X[Int]())"] if view else
               ["g1", "g1[Int]", "g1[Int]", "summon[T1[Int]].name", "g1[List[Int]]", "g2(1)", "g2(List(1))", "gd[Int]",
                "{ summon[NotGiven[T1[Int]]]; \"not\" }", 'summonFrom { case t: T1[Int] => t.name; case _ => "none" }',
                'typeChecks("summon[T1[Int]]").toString'])
    return f"""package c{n}
import scala.language.implicitConversions
import scala.util.NotGiven
import scala.compiletime.summonFrom
import scala.compiletime.testing.typeChecks
class X[A]
class Two[A]; object Two {{ given one: [A] => Two[A] = Two(); given two: [A] => Two[A] = Two() }}
class None0[A]
class U[A]; object U {{ given u: [A] => U[A] = U() }}
trait T1[A] {{ def name: String }}
def mk[A](s: String): T1[A] = new T1[A] {{ def name = s }}
trait Lo {{ {body("Lo")} }}
object T1 extends Lo {{ {body("T1")} }}
def g1[A](implicit s: T1[A]): String = s.name
def g2[A](a: A)(implicit s: T1[A]): String = s.name
def gd[A](implicit s: T1[A] = mk[A]("default")): String = s.name
def take(x: T1[Int]) = x.name
def takeAny[A](x: T1[A]) = x.name
object Outer {{ {body("Outer")}; object Inner {{ {body("Inner")}; inline def run: String = {r.choice(queries)} }} }}
object Run {{ def run: String = Outer.Inner.run }}
"""


# The ways a type T of level 0 gets its tag, and the terms quoted or matched with it.
TAG_CLAUSES = ["[T: Type]", "[T: Type]", "[T](using t: Type[T])", "[T <: AnyRef: Type]", "[T]", "[T: {Type, U}]"]
QUOTED = ["'{ val y: T = $x; y }", "'{ List[T]($x) }", "'{ Option.empty[T] }", "'{ (y: T) => y }", "'{ ident[T]($x) }",
          "'{ class L(val y: T); new L($x).y }", "'{ ${ help[T]('{ $x }) } }", "'{ val y = $x; ${ help('y) } }"]
TYPED = ["Type.of[T]", "Type.of[List[T]]", "summon[Type[T]]", "Type.of[(T, Int)]", "Expr.summon[U[T]]", "TypeRepr.of[T]",
         "Type.show[T]", "TypeRepr.of[Option[T]].show"]
MATCHES = ["Type.of[T] match { case '[t] => Type.show[t]; case _ => 1 }",
           "Type.of[T] match { case '[List[t]] => Type.of[t]; case '[t] => '{ Option.empty[t] } }",
           "Type.of[T] match { case '[a => b] => Type.of[(b, a)]; case _ => 1 }",
           "x match { case '{ $y: t } => '{ val z: t = $y; z }; case _ => x }",
           "x match { case '{ List[t]($y*) } => Type.of[t]; case _ => 1 }",
           "x match { case '{ type u; $y: Option[`u`] } => '{ $y: Option[u] }; case _ => 1 }",
           "Type.of[T] match { case '[type t <: AnyRef; `t`] => TypeRepr.of[t].show; case _ => 1 }"]
TAGS = ["", "", "", "given Type[T] = Type.of[T]; ", "given k: Type[T] = Type.of[T]; ", "given Type[Int] = Type.of[Int]; ",
        "val k: Type[T] = Type.of[T]; import k.given; "]


# Tags of T beside the one the macro gets: some hold another type, so that the output names the tag
# found.
STRING_TAG = "Type.of[String].asInstanceOf[Type[T]]"
OTHER_TAGS = [f"given Type[T] = {STRING_TAG}; ", f"given k: Type[T] = {STRING_TAG}; ", f"val k: Type[T] = {STRING_TAG}; ",
              "given Type[Int] = Type.of[Int]; ", "given Type[S] = Type.of[Long].asInstanceOf[Type[S]]; ",
              f"object O {{ given o: Type[T] = {STRING_TAG} }}; import O.given; ", "given Type[(T, S)] = Type.of[(T, S)]; ", ""]
SHOWN = ["Expr(Type.show[T])", "Expr(Type.show[(T, S)])", "Expr('{ Option.empty[T] }.asTerm.tpe.show)",
         "Expr('{ (y: T, z: S) => y }.asTerm.tpe.widen.show)", "Expr(TypeRepr.of[List[T]].show)",
         "Type.of[T] match { case '[t] => Expr(Type.show[(t, T)]) }",
         "Type.of[S] match { case '[List[T]] => Expr(\"list of \" + Type.show[T]); case '[t] => Expr(Type.show[t]) }",
         "Type.of[S] match { case '[List[t]] => Expr(Type.show[(t, T, S)]); case _ => Expr(\"none\") }",
         "x match { case '{ $y: t } => Expr(Type.show[(t, T)]) }",
         "x match { case '{ ident[T]($y) } => Expr(\"ident \" + Type.show[T]); case '{ $y: T } => Expr(\"value\"); case _ => Expr(\"none\") }",
         "'{ Option($x) } match { case '{ type u; $y: Option[`u`] } => Expr(Type.show[(u, S)]) }"]
SHOWING_CLAUSES = ["[T: Type, S: Type](x: Expr[T])(using q: Quotes)", "[T, S](x: Expr[T])(using t: Type[T], s: Type[S], q: Quotes)",
                   "[T, S](using t: Type[T], s: Type[S])(x: Expr[T])(using q: Quotes)"]


def expanded_quote_case(r):
    """A macro that shows types of level 0 by the tags in its scope, and a call in another file."""
    code = f"{r.choice(OTHER_TAGS)}{r.choice(['', '', r.choice(OTHER_TAGS)])}{r.choice(SHOWN)}"
    if r.random() < 0.3:
        clause, arg = r.choice([("(using z: Type[T])", f"(using {STRING_TAG})"), ("(using z: Type[S])", ""), ("(using Quotes)", "")])
        code = f"def in{clause}: Expr[String] = {{ {code} }}; in{arg}"
    call = r.choice(["[Int, List[Int]](1)", "[Int, List[Int]](ident[Int](1))", "[Boolean, Option[Int]](true)"])
    return f"""object Macros {{
  inline def show[T, S](inline x: T): String = ${{ impl[T, S]('x) }}
  def impl{r.choice(SHOWING_CLAUSES)}: Expr[String] = {{ import q.reflect.*; {code} }}
}}
""", f"Macros.show{call}"


def quote_case(r, n):
    """Macro code with quotes, type quotes and quote patterns of types of level 0, in two of three
    cases compiled and not expanded, else called from a second file (`MACROS_ABOVE`)."""
    if r.random() < 1 / 3:
        macros, call = expanded_quote_case(r)
        head = f"package c{n}\n"
        return (f"{head}import scala.quoted.*\ndef ident[T](t: T): T = t\n{macros}{MACROS_ABOVE}"
                f"{head}object Run {{ def run: String = {call} }}\n")
    body = r.choice([r.choice(QUOTED), r.choice(TYPED), r.choice(MATCHES), r.choice(MATCHES)])
    nested = r.random() < 0.2
    code = f"{{ {r.choice(TAGS)}{body} }}"
    if nested:
        code = f"{{ def in[S: Type](s: Expr[S]): Any = {code.replace('[T]', '[S]')}; in(x) }}"
    return f"""package c{n}
import scala.quoted.*
class U[T]
def ident[T](t: T): T = t
object Macros {{
  def help[S: Type](x: Expr[S])(using Quotes): Expr[S] = '{{ ident[S]($x) }}
  def impl{r.choice(TAG_CLAUSES)}(x: Expr[T])(using q: Quotes): Any = {{ import q.reflect.*; {code} }}
}}
object Run {{ def run: String = "compiled" }}
"""
