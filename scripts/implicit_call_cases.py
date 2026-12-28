"""Families of implicit_cases.py about calls: conversions to a context function or with `using`
clauses whose member takes a function, and inline conversions, transparent ones too."""

INT_LAMBDAS = ["((x: Int) => x)", "((x: Int) => x + 1)", "(x => x)", "(_ + 1)", "(inc)", "(ident)", "({ case x => x })"]
# The clauses of the method `run` of a conversion's result and of an extension method beside it,
# and arguments that fit them.
FUNCTION_CLAUSES = {
    "(using d: D)(f: Int => Int)": INT_LAMBDAS + ["(using dd)((x: Int) => x)"],
    "(using D)(f: Int => Int)": INT_LAMBDAS,
    "(f: Int => Int)(using d: D)": INT_LAMBDAS + ["(inc)(using dd)"],
    "(f: Int => Int)": INT_LAMBDAS,
    "[B](using n: N[B])(f: Int => B)": INT_LAMBDAS + ['((x: Int) => "a")'],
    "[B](f: Int => B)(using n: N[B])": INT_LAMBDAS + ['((x: Int) => "a")'],
    "(using d: D)(i: Int)": ["(1)", "(ident(1))", "(i = 1)"],
    "(i: Int)(using d: D)(f: Int => Int)": ["(1)" + l for l in INT_LAMBDAS],
    "(using d: D)(f: (Int, Int) => Int)": ["((x: Int, y: Int) => x)", "(_ + _)", "((x, y) => y)"],
    "(using d: D)(s: String)": ['("a")', '(ident("a"))'],
    "(using d: D)(f: D ?=> Int)": ["(1)", "(summon[D].n.length)", "((d: D) ?=> 1)"],
}
FUNCTION_ARGS = [a for args in FUNCTION_CLAUSES.values() for a in args] + ["((x: String) => 1)"]


def contextual_view(r, tag):
    """A conversion of an A1 to M that needs a D before, after or in its result, or none."""
    make = f'M("{tag}")'
    return r.choice([
        f"implicit def {tag}(x: A1)(using d: D): M = {make}",
        f"implicit def {tag}(x: A1): D ?=> M = {make}",
        f"implicit def {tag}(using d: D)(x: A1): M = {make}",
        f"implicit def {tag}[A <: A1](x: A): D ?=> M = {make}",
        f"given {tag}: Conversion[A1, D ?=> M] = _ => {make}",
        f"given {tag}: (d: D) => Conversion[A1, M] = _ => {make}",
        f"implicit def {tag}(x: A1): M = {make}"])


def function_case(r, n):
    """A call with a function, typed or not, on a qualifier converted in a context, beside
    extension methods of the same name."""
    places = {p: [] for p in ["A1", "Outer", "Inner"]}
    for i in range(r.randint(1, 2)):
        places[r.choice(["A1", "Outer", "Outer", "Inner"])].append(contextual_view(r, f"c{i}"))
    clauses = r.choice(list(FUNCTION_CLAUSES))
    if r.random() < 0.6:
        theirs = clauses if r.random() < 0.4 else r.choice(list(FUNCTION_CLAUSES))
        places[r.choice(["A1", "A1", "Outer"])].append(f'extension (x: A1) def run{theirs}: String = "ext"')
    args = FUNCTION_CLAUSES[clauses] if r.random() < 0.8 else FUNCTION_ARGS
    own = r.choice(["", "", "def run(b: Boolean): String = \"own\""])
    other = r.choice(["", "", 'def run(b: Boolean): String = n + ".b"'])
    body = lambda p: "; ".join(places[p])
    call = f'{r.choice(["A1()", "a1", "ident(A1())"])}.run{r.choice(args)}'
    return f"""package c{n}
import scala.language.implicitConversions
class D(val n: String)
given dd: D = D("dd")
class N[T](val n: String)
object N {{ given nInt: N[Int] = N("nInt"); given nString: N[String] = N("nString") }}
class M(val n: String) {{ def run{clauses}: String = n + ".run"; {other} }}
class A1 {{ {own} }}
object A1 {{ {body("A1")} }}
val a1 = A1()
def ident[T](t: T): T = t
def inc(x: Int): Int = x + 1
object Outer {{ {body("Outer")}; object Inner {{ {body("Inner")}; def run: String = {call} }} }}
object Run {{ def run: String = Outer.Inner.run }}
"""


CHECKED = ["val y: Int = 1", "val y: Int = Y()", "val y: Y = X()", "summon[N[Int]]", "summon[N[Y]]", "X().yes",
           "1.nope", "val y: M = X()"]


def inline_view(r, tag):
    """A conversion of an Int or a String to M, mostly inline, whose body may check code or
    summon."""
    code = r.choice(CHECKED)
    text = r.choice([f'"{tag}"', f'"{tag}"', f"\"{tag}\" + typeChecks(\"{code}\")",
                     f"\"{tag}\" + typeChecks(\"{code}\")", f'"{tag}" + summonInline[N[Int]].n'])
    make = f"{r.choice(['M', 'M', 'M2'])}({text})"
    prefix = r.choice(["inline ", "transparent inline ", "transparent inline ", ""])
    source = r.choice(["Int", "Int", "Any", "String"])
    if not prefix and ("typeChecks" in make or "summonInline" in make):
        prefix = "inline "
    return r.choice([
        f"implicit {prefix}def {tag}(x: {source}): M = {make}",
        f"implicit {prefix}def {tag}(x: {source}): M = {make}",
        f"implicit {prefix}def {tag}(x: {source})(using d: DummyImplicit): M = {make}",
        f"implicit {prefix}def {tag}[A](x: A): M = {make}",
        f"implicit {prefix}def {tag}(x: {source}): DummyImplicit ?=> M = {make}"])


def inline_case(r, n):
    """A value or qualifier converted by an inline conversion, whose expansion may have a more
    precise type, check code or summon."""
    places = {p: [] for p in ["LoM", "M", "Outer", "Inner"]}
    for i in range(r.randint(1, 2)):
        places[r.choice(["LoM", "M", "Outer", "Outer", "Inner"])].append(inline_view(r, f"c{i}"))
    if r.random() < 0.2:
        places["Outer"].append('extension (x: Int) def sub: String = "ext"')
    body = lambda p: "; ".join(places[p])
    e = r.choice(["1", "1", "ident(1)", "one", '"s"'])
    more_precise = [f"{e}.sub"] * 4 if "M2(" in "".join(map(body, places)) else []
    query = r.choice(more_precise + [f"m({e})", f"m({e})", f"{e}.tag", f"{e}.sub", f'{e}.foo("a")', f"{{ val x: M = {e}; x.n }}",
                      f"{{ val x: M2 = {e}; x.sub }}", f"mg({e})", f"{e}.tag + m({e})"])
    return f"""package c{n}
import scala.language.implicitConversions
import scala.compiletime.summonInline
import scala.compiletime.testing.typeChecks
class N[T](val n: String)
object N {{ given nInt: N[Int] = N("nInt") }}
class X; class Y
implicit def xy(x: X): Y = Y()
extension (x: X) def yes: String = "yes"
class M(val n: String) {{ def tag = n + ".tag"; def foo(s: String) = n + ".foo" }}
class M2(n: String) extends M(n + "2") {{ def sub = n + ".sub" }}
def ident[T](t: T): T = t
def m(x: M) = x.n
def mg[T <: M](x: T) = x.n
val one = 1
trait LoM {{ {body("LoM")} }}
object M extends LoM {{ {body("M")} }}
object Outer {{ {body("Outer")}; object Inner {{ {body("Inner")}; def run: String = {query} }} }}
object Run {{ def run: String = Outer.Inner.run }}
"""
