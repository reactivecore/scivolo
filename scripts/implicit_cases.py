"""Generates small programs with givens, conversions and extension methods for implicit_oracle.py.

Each case is a package cN with `object Run { def run: String }`; the string names the givens,
conversions and extensions the compiler took. A change here changes the cases of every seed:
re-record tests/implicit-oracle/known.tsv.
"""
import random

from implicit_call_cases import function_case, inline_case
from implicit_nested_cases import further_case, quote_case, unspecific_case

MONO = ["Int", "Boolean", "String", "P", "Q", "List[Int]", "List[Q]", "List[P]", "In[Int]", "In[?]",
        "In[? <: P]", "In[Q]", "Option[Boolean]", "Co[Q]", "Co[P]", "Any", "AnyVal", "AnyRef",
        "(Int, Boolean)", "Int => Int", "Q => Int"]
QUERY_TYPES = MONO + ["List[List[Int]]", "In[? <: Int]", "In[? <: Q]", "In[? >: Q]", "Option[Q]",
                      "List[Nothing]", "Nothing", "In[In[Int]]", "(Q, Int)", "Co[Nothing]",
                      "List[Option[Boolean]]", "P => Int", "Option[Int]", "In[P]"]
POLY = [("[A]", "A"), ("[A <: P]", "A"), ("[A <: AnyVal]", "A"), ("[A >: Q]", "A"), ("[A]", "List[A]"),
        ("[A]", "In[A]"), ("[A]", "In[? <: A]"), ("[A]", "In[? >: A]"), ("[A]", "Co[A]"),
        ("[A <: P]", "Co[A]"), ("[A]", "A => Int"), ("[A, B]", "(A, B)"), ("[A]", "Option[A]"),
        ("[F[_]]", "F[Int]"), ("[F[_]]", "F[Q]"), ("[A]", "(A, A)"), ("[A <: P]", "List[A]")]
COND = [("[A]", ["N[A]"], "List[A]"), ("[A]", ["N[A]"], "Option[A]"), ("[A]", ["N[A]"], "In[A]"),
        ("[A, B]", ["N[A]", "N[B]"], "(A, B)"), ("[A]", ["N[List[A]]"], "A"),
        ("[A]", ["N[A]"], "A => Int"), ("[A]", ["N[A]"], "Co[A]"), ("[A <: P]", ["N[P]"], "List[A]")]
EXPRS = ["1", "true", '"s"', "Q()", "(Q(): P)", "List(1)", "List(Q())", "Nil", "None", "Some(true)",
         "In[Int]()", "In[Q]()", "(1, true)", "(x: Int) => x", "ident(1)", "ident(List(Q()))",
         "Co[Q]()", "inw", "List(List(1))", "(Q(), 1)", "Option(Q())", 'List(1, "a")', "inq"]
LAMBDAS = ["(x: Int) => true", "(x: Q) => 1", "(x: P) => List(x)", "(x: List[Int]) => x.head",
           "ident((x: Int) => Q())", "(x: Int) => None"]


THEMES = [
    (["Q", "P", "Any", "AnyRef"], [("[A]", "A"), ("[A <: P]", "A"), ("[A >: Q]", "A")], [],
     ["Q()", "(Q(): P)", "ident(Q())"], ["Q", "P", "Any", "AnyRef", "Nothing"]),
    (["Int", "AnyVal", "Any", "Boolean"], [("[A]", "A"), ("[A <: AnyVal]", "A")], [],
     ["1", "true", "ident(1)"], ["Int", "Boolean", "AnyVal", "Any"]),
    (["List[Int]", "List[Q]", "List[P]", "Int", "Q", "P"],
     [("[A]", "List[A]"), ("[A]", "A"), ("[A <: P]", "List[A]"), ("[F[_]]", "F[Int]"), ("[F[_]]", "F[Q]")],
     [("[A]", ["N[A]"], "List[A]"), ("[A <: P]", ["N[P]"], "List[A]"), ("[A]", ["N[List[A]]"], "A")],
     ["List(1)", "List(Q())", "Nil", "ident(List(Q()))", "List(List(1))", 'List(1, "a")'],
     ["List[Int]", "List[Q]", "List[P]", "List[Nothing]", "List[List[Int]]"]),
    (["In[Int]", "In[?]", "In[? <: P]", "In[Q]", "In[P]", "Q", "Int"],
     [("[A]", "In[A]"), ("[A]", "In[? <: A]"), ("[A]", "In[? >: A]"), ("[A]", "A"), ("[F[_]]", "F[Q]"),
      ("[A <: P]", "In[A]")],
     [("[A]", ["N[A]"], "In[A]")],
     ["In[Int]()", "In[Q]()", "inw", "inq", "ident(In[Q]())"],
     ["In[Int]", "In[?]", "In[? <: P]", "In[Q]", "In[P]", "In[? <: Q]", "In[? >: Q]", "In[? <: Int]", "In[In[Int]]"]),
    (["Co[Q]", "Co[P]", "Q", "P"], [("[A]", "Co[A]"), ("[A <: P]", "Co[A]"), ("[A]", "A"), ("[F[_]]", "F[Q]")],
     [("[A]", ["N[A]"], "Co[A]")], ["Co[Q]()", "Co[P]()", "ident(Co[Q]())"],
     ["Co[Q]", "Co[P]", "Co[Nothing]", "Co[Any]"]),
    (["Int => Int", "Q => Int", "P => Int", "Int", "Q"], [("[A]", "A => Int"), ("[A]", "A"), ("[A, B]", "A => B")],
     [("[A]", ["N[A]"], "A => Int")], ["(x: Int) => x", "(x: Q) => 1", "(x: P) => 1"],
     ["Int => Int", "Q => Int", "P => Int"]),
    (["(Int, Boolean)", "Option[Boolean]", "Int", "Boolean", "Q"],
     [("[A, B]", "(A, B)"), ("[A]", "Option[A]"), ("[A]", "(A, A)"), ("[A]", "A")],
     [("[A, B]", ["N[A]", "N[B]"], "(A, B)"), ("[A]", ["N[A]"], "Option[A]")],
     ["(1, true)", "(Q(), 1)", "None", "Some(true)", "Option(Q())", "(1, 1)"],
     ["(Int, Boolean)", "(Q, Int)", "Option[Boolean]", "Option[Q]", "Option[Int]", "(Int, Int)"]),
]


def given_def(r, name, old, theme):
    kind = r.choice(["mono", "mono", "poly", "poly", "cond"])
    themed = r.random() < 0.75
    if kind == "cond" and themed and not theme[2]:
        kind = "poly"
    if kind == "mono":
        t = r.choice(theme[0] if themed else MONO)
        if old:
            return f'implicit val {name}: N[{t}] = mk("{name}")'
        return f'given {name}: N[{t}] = mk("{name}")'
    if kind == "poly":
        tps, t = r.choice(theme[1] if themed else POLY)
        if old:
            return f'implicit def {name}{tps}: N[{t}] = mk("{name}")'
        return f'given {name}: {tps} => N[{t}] = mk("{name}")'
    tps, deps, t = r.choice(theme[2] if themed else COND)
    names = [f"e{i}" for i in range(len(deps))]
    text = ' + "," + '.join(f"{n}.n" for n in names)
    by_name = r.random() < 0.15
    params = ", ".join(f"{n}: {'=> ' if by_name else ''}{d}" for n, d in zip(names, deps))
    if old:
        return f'implicit def {name}{tps}(implicit {params}): N[{t}] = mk("{name}(" + {text} + ")")'
    return f'given {name}: {tps} => ({params}) => N[{t}] = mk("{name}(" + {text} + ")")'


def given_query(r, theme):
    k = r.randrange(12)
    themed = r.random() < 0.85
    e = r.choice(theme[3] if themed else EXPRS)
    qt = r.choice(theme[4] if themed else QUERY_TYPES)
    if k < 3:
        return f"summon[N[{qt}]].n"
    if k == 3:
        return f"implicitly[N[{qt}]].n"
    if k < 6:
        return f"id({e})"
    if k == 6:
        return f"idl({r.choice(['List(1)', 'List(Q())', 'Nil', 'List(List(1))', 'List(None)', 'List(inw)', 'ident(List(Q()))'])})"
    if k == 7:
        return f"first({e})"
    if k == 8:
        return f"fres({r.choice(LAMBDAS)})"
    if k == 9:
        return f"fpar({r.choice(LAMBDAS)})"
    if k == 10:
        return f"idIn(qg(ofG(1, {e})))"
    return f"{{ val x: N[{qt}] = summon; x.n }}"


def givens_case(r, n):
    v = r.choice(["", "", "+", "-"])
    theme = r.choice(THEMES)
    places = {p: [] for p in ["Lo", "N", "Q", "In", "Imp", "Outer", "Inner"]}
    count = r.randint(2, 5)
    for i in range(count):
        p = r.choice(["Lo", "Lo", "N", "N", "N", "Q", "In", "Imp", "Outer", "Inner"])
        name = "x" if p in ("Outer", "Inner", "Imp") and r.random() < 0.3 else f"g{i}"
        if any(name in d for d in places[p]):
            name = f"g{i}"
        places[p].append(given_def(r, name, r.random() < 0.2, theme))
    body = lambda p: "; ".join(places[p])
    imp = r.choice(["", "import Imp.given; ", "import Imp.*; "]) if places["Imp"] else ""
    return f"""package c{n}
trait N[{v}T] {{ def n: String }}
def mk[T](s: String): N[T] = new N[T] {{ def n = s }}
class P; class Q extends P
object Q {{ {body("Q")} }}
class In[T]; class Co[+T]
object In {{ {body("In")} }}
def ident[T](t: T): T = t
def id[T](x: T)(using n: N[T]): String = n.n
def idl[T](x: List[T])(using n: N[T]): String = n.n
def first[T](using n: N[T])(x: T): String = n.n
def fres[A, B](f: A => B)(using n: N[B]): String = n.n
def fpar[A, B](f: A => B)(using n: N[A]): String = n.n
class G[A] {{ type R }}
type Aux[A, B] = G[A] {{ type R = B }}
def ofG[A, B](a: A, b: B): Aux[A, B] = new G[A] {{ type R = B }}
def qg[A](g: G[A]): In[g.R] = In()
def idIn[T](s: In[T])(using n: N[T]): String = n.n
val inw: In[?] = In[Int]()
val inq: In[? <: Q] = In[Q]()
trait Lo {{ {body("Lo")} }}
object N extends Lo {{ {body("N")} }}
object Imp {{ {body("Imp")} }}
object Outer {{ {body("Outer")}; object Inner {{ {imp}{body("Inner")}; def run: String = {given_query(r, theme)} }} }}
object Run {{ def run: String = Outer.Inner.run }}
"""


SOURCES = ["Int", "String", "P", "Q", "Inv[Int]", "Inv[?]", "List[Int]", "Any", "AnyVal", "A1", "Boolean"]
POLY_SOURCES = [("[A]", "A"), ("[A <: P]", "A"), ("[A]", "Inv[A]"), ("[A]", "List[A]"),
                ("[A <: AnyVal]", "A"), ("[A]", "Inv[? <: A]"), ("[A >: Q]", "A")]
VIEW_EXPRS = ["1", '"s"', "Q()", "Inv(1)", "d", "List(1)", "A1()", "true", "ident(1)", "Nil", "(Q(): P)",
              "Inv(Q())", "ident(A1())"]


FITS = {
    "1": (["Int", "AnyVal", "Any"], [("[A]", "A"), ("[A <: AnyVal]", "A")]),
    "ident(1)": (["Int", "AnyVal", "Any"], [("[A]", "A"), ("[A <: AnyVal]", "A")]),
    "true": (["Boolean", "AnyVal", "Any"], [("[A]", "A"), ("[A <: AnyVal]", "A")]),
    '"s"': (["String", "Any"], [("[A]", "A")]),
    "Q()": (["Q", "P", "Any"], [("[A]", "A"), ("[A <: P]", "A"), ("[A >: Q]", "A")]),
    "(Q(): P)": (["Q", "P", "Any"], [("[A]", "A"), ("[A <: P]", "A"), ("[A >: Q]", "A")]),
    "Inv(1)": (["Inv[Int]", "Inv[?]", "Any"], [("[A]", "Inv[A]"), ("[A]", "Inv[? <: A]"), ("[A]", "A")]),
    "Inv(Q())": (["Inv[Q]", "Inv[P]", "Inv[?]", "Inv[? <: P]"], [("[A]", "Inv[A]"), ("[A]", "Inv[? <: A]"), ("[A <: P]", "Inv[A]")]),
    "d": (["Inv[Int]", "Inv[?]", "Any"], [("[A]", "Inv[A]"), ("[A]", "Inv[? <: A]"), ("[A]", "A")]),
    "List(1)": (["List[Int]", "List[Any]", "Seq[Int]", "Any"], [("[A]", "List[A]"), ("[A]", "A"), ("[A]", "Seq[A]")]),
    "Nil": (["List[Int]", "List[Nothing]", "Any"], [("[A]", "List[A]"), ("[A]", "A")]),
    "A1()": (["A1", "Any", "AnyRef"], [("[A]", "A"), ("[A <: AnyRef]", "A")]),
    "ident(A1())": (["A1", "Any", "AnyRef"], [("[A]", "A"), ("[A <: AnyRef]", "A")]),
}


def view_def(r, name, target, e):
    make = f'{target}("{name}")'
    if r.random() < 0.01:
        return f"implicit def {name}(x: {r.choice(FITS[e][0])}): DummyImplicit ?=> {target} = {make}"
    k = r.randrange(9)
    themed = r.random() < 0.75
    src = r.choice(FITS[e][0] if themed else SOURCES)
    tps, s = r.choice(FITS[e][1] if themed else POLY_SOURCES)
    if k < 3:
        return f"implicit def {name}(x: {src}): {target} = {make}"
    if k < 5:
        return f"implicit def {name}{tps}(x: {s}): {target} = {make}"
    if k == 5:
        return f"given {name}: Conversion[{src}, {target}] = _ => {make}"
    if k == 6:
        return f"given {name}: {tps} => Conversion[{s}, {target}] = _ => {make}"
    if k == 7:
        return f"implicit def {name}(x: {src})(using dm: DummyImplicit): {target} = {make}"
    return f"implicit val {name}: ({src} => {target}) = _ => {make}"


def view_query(r, e):
    k = r.randrange(11)
    if k < 3:
        return f"m({e})"
    if k == 3:
        return f"{e}.tag"
    if k == 4:
        return f'{e}.foo("a")'
    if k == 5:
        return f"{{ val x: M = {e}; x.n }}"
    if k == 6:
        return f"mg({e})"
    if k == 7:
        return f"List[M]({e}).head.n"
    if k == 8:
        return f'{e}.foo(s = "a")'
    if k == 9:
        return f'{e}("a")'
    return f"mm({e}, {r.choice(VIEW_EXPRS)})"


def views_case(r, n):
    places = {p: [] for p in ["LoM", "M", "Q", "Inv", "Imp", "Outer", "Inner"]}
    e = r.choice(VIEW_EXPRS)
    for i in range(r.randint(1, 4)):
        p = r.choice(["LoM", "M", "M", "Q", "Inv", "Imp", "Outer", "Outer", "Inner"])
        name = "x" if p in ("Outer", "Inner", "Imp") and r.random() < 0.35 else f"c{i}"
        if any(f" {name}" in d for d in places[p]):
            name = f"c{i}"
        places[p].append(view_def(r, name, r.choice(["M", "M", "M", "M2"]), e))
    body = lambda p: "; ".join(places[p])
    imp = r.choice(["", "import Imp.given; ", "import Imp.*; "]) if places["Imp"] else ""
    return f"""package c{n}
import scala.language.implicitConversions
class M(val n: String) {{ def tag = n; def foo(s: String) = n + ".foo"; def apply(s: String) = n + ".apply" }}
class M2(n: String) extends M(n + "2")
class A1 {{ def foo(i: Int) = "A1.foo"; def apply(i: Int) = "A1.apply" }}
class Inv[T](val v: T); class P; class Q extends P
object Q {{ {body("Q")} }}
object Inv {{ {body("Inv")} }}
def ident[T](t: T): T = t
def m(x: M) = x.n
def mg[T <: M](x: T) = x.n
def mm(x: M, y: M) = x.n + y.n
val d: Inv[?] = Inv(1)
trait LoM {{ {body("LoM")} }}
object M extends LoM {{ {body("M")} }}
object Imp {{ {body("Imp")} }}
object Outer {{ {body("Outer")}; object Inner {{ {imp}{body("Inner")}; def run: String = {view_query(r, e)} }} }}
object Run {{ def run: String = Outer.Inner.run }}
"""


RECEIVERS = ["A1", "Int", "List[Int]", "P", "Q", "Any"]
EXT_EXPRS = ["A1()", "1", "List(1)", "Q()", "(Q(): P)", "ident(A1())", '"s"', "Nil", "List(Q())"]


EXT_FITS = {"A1()": ["A1", "Any"], "1": ["Int", "Any"], "List(1)": ["List[Int]", "Any"], "Q()": ["Q", "P", "Any"],
            "(Q(): P)": ["P", "Q", "Any"], "ident(A1())": ["A1", "Any"], '"s"': ["Any"], "Nil": ["List[Int]", "Any"],
            "List(Q())": ["List[Q]", "List[P]", "Any"]}


def ext_def(r, tag, e):
    k = r.randrange(9)
    recv = r.choice(EXT_FITS[e] if r.random() < 0.75 else RECEIVERS)
    if k < 3:
        return f'extension (a: {recv}) def {r.choice(["foo(s: String)", "bar", "bar"])}: String = "{tag}"'
    if k < 5:
        tps, s = r.choice([("[T]", "T"), ("[T]", "List[T]"), ("[T <: P]", "T"), ("[T <: AnyRef]", "T")])
        return f'extension {tps}(a: {s}) def bar: String = "{tag}"'
    if k == 5:
        return f'extension [T](a: T)(using n: N[T]) def bar: String = "{tag}(" + n.n + ")"'
    if k == 6:
        return f'extension [T](a: List[T])(using n: N[T]) def bar: String = "{tag}(" + n.n + ")"'
    if k == 7:
        return f'extension (a: {recv}) def bar(using n: N[Int]): String = "{tag}(" + n.n + ")"'
    return f'implicit def v{tag}(x: {recv}): B1 = B1("{tag}")'


def ext_case(r, n):
    places = {p: [] for p in ["A1", "Q", "Ops", "GivenOps", "Outer", "Inner", "Top"]}
    e = r.choice(EXT_EXPRS)
    for i in range(r.randint(1, 4)):
        p = r.choice(["A1", "Q", "Ops", "GivenOps", "GivenOps", "Outer", "Inner", "Top"])
        places[p].append(ext_def(r, f"{p}{i}", e))
    body = lambda p: "; ".join(places[p])
    imp = r.choice(["", "import Ops.*; "]) if places["Ops"] else ""
    given_ops = f"given ops: AnyRef with {{ {body('GivenOps')} }}" if places["GivenOps"] else ""
    where = r.choice(["Outer", "Top"])
    q = r.choice([f"{e}.bar", f"{e}.bar", f'{e}.foo("a")', f"{e}.foo(1)", f"List({e}).bar"])
    return f"""package c{n}
import scala.language.implicitConversions
trait N[T] {{ def n: String }}
def mk[T](s: String): N[T] = new N[T] {{ def n = s }}
object N {{ given nInt: N[Int] = mk("nInt"); given nQ: N[Q] = mk("nQ"); given nList: [A] => (e: N[A]) => N[List[A]] = mk("nList") }}
class A1 {{ def foo(i: Int) = "A1.foo" }}
object A1 {{ {body("A1")} }}
class B1(val n: String) {{ def foo(s: String) = n + ".foo"; def bar = n + ".bar" }}
class P; class Q extends P
object Q {{ {body("Q")} }}
def ident[T](t: T): T = t
object Ops {{ {body("Ops")} }}
{body("Top")}
{given_ops if where == "Top" else ""}
object Outer {{ {given_ops if where == "Outer" else ""}; {body("Outer")}; object Inner {{ {imp}{body("Inner")}; def run: String = {q} }} }}
object Run {{ def run: String = Outer.Inner.run }}
"""


# The members a call may name: the parameter clauses of A1's (which take an Int or a function on
# it), of M's (a String), and the arguments tried.
SHAPES = {
    "foo": ("(i: Int)", "(s: String)", ['("a")', "(1)", '(s = "a")', "(i = 1)", '(ident("a"))', "(W())", '({ "a" })',
                                        '(if true then "a" else "b")', "(x => x)", "(str)"]),
    "two": ("(i: Int)(j: Int)", "(s: String)(t: String)", ['("a")("b")', '(1)("b")', '("a")(1)', '(s = "a")(t = "b")',
                                                          '(ident("a"))(W())', "(1)(2)"]),
    "nm": ("(a: Int, b: Int)", '(a: String, b: String = "d")', ['("a")', '(b = "y", a = "x")', '(a = "x")', '("x", b = "y")',
                                                                '(1, b = "y")', "(b = 1, a = 2)", '(b = W(), a = "x")']),
    "fn": ("(f: Int => Int)", "(f: String => String)", ["(x => x)", "((s: String) => s)", "((i: Int) => i)", '(_ + "a")',
                                                       "(ident)", "({ case s => s })", '(x => "a")', "(_.trim)"]),
    "gen": ("[T <: Int](t: T)", "[T <: String](t: T)", ['("a")', "(1)", '[String]("a")', '(t = "a")', "(Nil)", "(W())"]),
    "us": ("(i: Int)(using d: DummyImplicit)", "(s: String)(using n: N[Int])", ['("a")', "(1)", '("a")(using nn)', "(W())"]),
    "fld": ("", "", ['("a")', "(1)", '(s = "a")', "(ident(\"a\"))", "(W())"]),
    "apply": ("(i: Int)", "(s: String)", ['("a")', "(1)", '(s = "a")', "(W())", "(x => x)"]),
}
CALL_QUALIFIERS = ["A1()", "a1", "ident(A1())", "(A1(): A0)", "h.a", "Some(A1()).get"]


def member(name, clauses, tag):
    """Member `name` of a class, with parameter clauses `clauses`, that gives `tag`."""
    if name == "fld":
        return f'val fld: F{"1" if tag == "A1" else "2"} = F{"1" if tag == "A1" else "2"}()'
    return f'def {name}{clauses}: String = {"n + " if tag != "A1" else ""}"{"A1" if tag == "A1" else ""}.{name}"'


def provider(r, i, name, clauses):
    """A conversion to M or M2, or an extension method `name`, that serves a call on an A1."""
    tag = f"c{i}"
    k = r.randrange(9)
    src = r.choice(["A1", "A1", "A0", "Any"])
    target = r.choice(["M", "M", "M2"])
    if k < 3:
        return f'implicit def {tag}(x: {src}): {target} = {target}("{tag}")'
    if k == 3:
        return f'given {tag}: Conversion[{src}, {target}] = _ => {target}("{tag}")'
    if k == 4:
        return f'implicit def {tag}[A <: {src}](x: A): {target} = {target}("{tag}")'
    if k == 5:
        return f'given {tag}: [A <: {src}] => Conversion[A, {target}] = _ => {target}("{tag}")'
    if name in ("fld", "apply"):
        extension = f'extension (x: {src}) def {name}(s: String): String = "{tag}.{name}"'
    elif name == "gen":
        extension = f'extension (x: {src}) def {name}[T <: String](t: T): String = "{tag}.{name}"'
    else:
        extension = f'extension (x: {src}) def {name}{clauses}: String = "{tag}.{name}"'
    return extension if k < 8 else f"given {tag}: AnyRef with {{ {extension} }}"


def calls_case(r, n):
    """A call whose qualifier or arguments need an implicit: named arguments, lambdas, several
    clauses, applied values."""
    name = r.choice(list(SHAPES))
    own, theirs, args = SHAPES[name]
    places = {p: [] for p in ["A1", "M", "Imp", "Outer", "Inner"]}
    for i in range(r.randint(1, 3)):
        p = r.choice(["A1", "A1", "Imp", "Outer", "Outer", "Inner"])
        places[p].append(provider(r, i, name, theirs))
    if r.random() < 0.5:
        places[r.choice(["Outer", "Inner"])].append(r.choice(
            ['implicit def w(x: W): String = "w"', 'given w: Conversion[W, String] = _ => "w"',
             "implicit def wi(x: W): Int = 1"]))
    body = lambda p: "; ".join(places[p])
    imp = r.choice(["", "import Imp.given; ", "import Imp.*; "]) if places["Imp"] else ""
    has_own = r.random() < 0.7
    call = f'{r.choice(CALL_QUALIFIERS)}{"" if name == "apply" else "." + name}{r.choice(args)}'
    query = r.choice([call, call, f"{{ val x: String = {call}; x }}", f"ident({call})"])
    return f"""package c{n}
import scala.language.implicitConversions
trait N[T] {{ def n: String }}
given nn: N[Int] = new N[Int] {{ def n = "nn" }}
class W
class F1 {{ def apply(i: Int): String = "F1.apply" }}
class F2 {{ def apply(s: String): String = "F2.apply" }}
class A0
class A1 extends A0 {{ {member(name, own, "A1") if has_own else ""} }}
object A1 {{ {body("A1")} }}
class M(val n: String) {{ {member(name, theirs, "M")} }}
class M2(val n: String) {{ {member(name, r.choice([own, theirs]), "M2")} }}
class H {{ val a: A1 = A1() }}
val h = H()
val a1 = A1()
val str = "str"
def ident[T](t: T): T = t
object Imp {{ {body("Imp")} }}
object Outer {{ {body("Outer")}; object Inner {{ {imp}{body("Inner")}; def run: String = {query} }} }}
object Run {{ def run: String = Outer.Inner.run }}
"""


# The methods of a class of syntax a higher-kinded conversion gives, with `using` clauses and context
# bounds before, between and after the arguments, and the arguments tried on an St[Int] or a List[Int].
SYNTAX = {
    "before": ("(using M: Mo[F])(p: A => Int)", "M.n", ["(_ + 1)", "(x => 1)", "((x: Int) => x)", "(using mk1)(_ + 1)"]),
    "between": ("(i: Int)(using M: Mo[F])(p: A => Int)", "M.n", ["(1)(_ + 1)", "(1)(x => x)", "(i = 1)(_ + 1)", '("a")(_ + 1)']),
    "after": ("(p: A => Int)(using M: Mo[F])", "M.n", ["(_ + 1)", "(x => 1)", "(p = _ + 1)", "(_ + 1)(using mk1)"]),
    "around": ("(using M: Mo[F])(a: A)(using N: N[A])", 'M.n + "," + N.n', ["(1)", "(a = 1)", "(ident(1))"]),
    "bound": ("[B: N](b: B)(f: A => B)", "summon[N[B]].n", ["(1)(_ + 1)", '("a")(x => "b")', "(b = 1)(x => x)"]),
    "kind": ("[G[_]: Mo, B](f: A => G[B])", "summon[Mo[G]].n", ["(x => St(x))", "(List(_))", "(x => List(St(x)))"]),
    "none": ("(using M: Mo[F])", "M.n", ["", "(using mk1)"]),
}
CARRIERS = ["St(1)", "List(1)", "ident(St(1))", "Some(St(1)).get", "Sub(1)", "st"]


def syntax_view(r, i, name):
    """A conversion to a class of syntax `Ops` or `Ops2`, higher-kinded or of one carrier."""
    tag, k = f"c{i}", r.randrange(8)
    bound = r.choice(["", "", "", ": Mo"])
    if k < 4:
        return f'implicit def {tag}[F[_]{bound}, A](fa: F[A]): Ops[F, A] = new Ops("{tag}", fa)'
    if k == 4:
        return f'given {tag}: [F[_], A] => Conversion[F[A], Ops[F, A]] = fa => new Ops("{tag}", fa)'
    if k == 5:
        return f'implicit def {tag}[A](fa: St[A]): Ops2[St, A] = new Ops2("{tag}", fa)'
    if k == 6:
        return f'implicit def {tag}[F[_], A](o: Ops[F, A]): Ops2[F, A] = new Ops2("{tag}", o.fa)'
    clauses, text, _ = SYNTAX[name]
    return (f'extension [F[_], A](fa: F[A]) def {name}{clauses}: String = '
            f'"{tag}.{name}(" + {text} + ")"')


def syntax_case(r, n):
    """A call on a qualifier converted to a class of syntax, as those of cats, with `using`
    clauses or context bounds beside its arguments."""
    name = r.choice(list(SYNTAX))
    clauses, text, args = SYNTAX[name]
    places = {p: [] for p in ["St", "Mo", "Imp", "Outer", "Inner"]}
    for i in range(r.randint(1, 3)):
        places[r.choice(["St", "Imp", "Outer", "Outer", "Inner"])].append(syntax_view(r, i, name))
    for carrier in ["St", "List"]:
        if r.random() < 0.85:
            places[r.choice(["Mo", "Mo", "Outer"])].append(f'given m{carrier}: Mo[{carrier}] = Mo("m{carrier}")')
    if r.random() < 0.15:
        places["Mo"].append('given mAny: [F[_]] => Mo[F] = Mo("mAny")')
    body = lambda p: "; ".join(places[p])
    imp = r.choice(["import Imp.given; ", "import Imp.*; ", "import Imp.*; "]) if places["Imp"] else ""
    method = f'def {name}{clauses}: String = n + ".{name}(" + {text} + ")"'
    other = r.choice(["", f'def {name}(s: String): String = n + ".{name}"', method])
    own = r.choice(["", "", f'def {name}(s: Boolean): String = "own"'])
    call = f"{r.choice(CARRIERS)}.{name}{r.choice(args)}"
    query = r.choice([call, call, f"{{ val x: String = {call}; x }}", f"ident({call})"])
    return f"""package c{n}
import scala.language.implicitConversions
class N[T](val n: String)
object N {{ given nInt: N[Int] = N("nInt"); given nString: N[String] = N("nString") }}
class Mo[F[_]](val n: String)
object Mo {{ {body("Mo")} }}
def mk1: Mo[St] = Mo("mk1")
class St[A](val a: A) {{ {own} }}
class Sub(i: Int) extends St[Int](i)
class Ops[F[_], A](val n: String, val fa: F[A]) {{ {method} }}
class Ops2[F[_], A](val n: String, val fa: F[A]) {{ {other} }}
object St {{ {body("St")} }}
val st: St[Int] = St(1)
def ident[T](t: T): T = t
object Imp {{ {body("Imp")} }}
object Outer {{ {body("Outer")}; object Inner {{ {imp}{body("Inner")}; def run: String = {query} }} }}
object Run {{ def run: String = Outer.Inner.run }}
"""


FAMILIES = [givens_case, views_case, calls_case, givens_case, views_case, calls_case, ext_case,
            syntax_case, views_case, calls_case, syntax_case, further_case, unspecific_case, ext_case,
            givens_case, function_case, quote_case, givens_case, inline_case, further_case, ext_case,
            syntax_case, function_case, unspecific_case, syntax_case, inline_case, calls_case, ext_case]


def case(seed, n):
    """The source of case `n` of `seed`."""
    return FAMILIES[n % len(FAMILIES)](random.Random(seed * 1000003 + n), n)
