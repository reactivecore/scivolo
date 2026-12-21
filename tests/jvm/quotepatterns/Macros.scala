// Macros that match quote patterns whose type arguments are inferred, or bind type variables in
// contravariant positions and in the qualifiers of selections.
import scala.quoted.*

def id[A](a: A): A = a
def two[A, B](a: A, b: B): A = a
def sized[A <: CharSequence](a: A): Int = a.length
def lower[A >: String](a: A): A = a
def app[A, B](a: A)(f: A => B): B = f(a)
def inv[A](xs: Array[A]): Int = xs.length
def fun[A](f: A => Int): Int = 0
def none[A]: Option[A] = None
def poly[A](xs: A*): Int = xs.size
def ctx[A](a: A)(using o: Ordering[A]): A = a
class Box[A](val a: A):
  def map[B](f: A => B): Box[B] = new Box(f(a))
case class P[A, B](a: A, b: B)
object Pre:
  val k = 5

object Calls:
  inline def m(inline x: Any): String = ${ impl('x) }
  def impl(x: Expr[Any])(using Quotes): Expr[String] =
    def s(e: Expr[Any]): String = e.show
    val r = x match
      case '{ id($a) } => "id " + s(a)
      case '{ two($a, $b) } => "two " + s(a) + " " + s(b)
      case '{ sized($a) } => "sized " + s(a)
      case '{ lower($a) } => "lower " + s(a)
      case '{ inv($a) } => "inv " + s(a)
      case '{ poly(${ Varargs(as) }*) } => "poly " + as.map(s)
      case '{ List($a) } => "list1 " + s(a)
      case '{ List($a, $b) } => "list2 " + s(a) + " " + s(b)
      case '{ List(${ Varargs(as) }*) } => "list " + as.size
      case '{ Some($a) } => "some " + s(a)
      case '{ Option($a) } => "option " + s(a)
      case '{ ($a, $b) } => "pair " + s(a) + " " + s(b)
      case '{ ($a, $b, $c) } => "triple " + s(b)
      case '{ ($a: Any) -> ($b: Any) } => "arrow " + s(a) + " " + s(b)
      case '{ Map($a, $b) } => "map " + s(a)
      case '{ P($a, $b) } => "P " + s(a) + " " + s(b)
      case '{ new Box($a) } => "box " + s(a)
      case '{ new P($a, 2) } => "newP2 " + s(a)
      case '{ Set(1, $a) } => "set " + s(a)
      case '{ fun($f) } => "fun " + s(f)
      case '{ Vector.fill($n)($a) } => "fill " + s(n) + " " + s(a)
      case '{ Nil } => "nil"
      case '{ None } => "none"
      case '{ Pre.k } => "k"
      case '{ ($a: Int) + ($b: Int) } => "plus " + s(a) + " " + s(b)
      case '{ if $c then $a else $b } => "if " + s(a)
      case '{ $a: String } => "string"
      case _ => "other"
    Expr(r)

  inline def n(inline x: Any): String = ${ nested('x) }
  def nested(x: Expr[Any])(using Quotes): Expr[String] =
    val wanted = 3
    val r = x match
      case '{ List(Some($a)) } => "list some " + a.show
      case '{ List(id($a), $b) } => "list id " + a.show + " " + b.show
      case '{ Some(List(${ Varargs(as) }*)) } => "some list " + as.size
      case '{ Some(${ Expr(`wanted`) }: Int) } => "some wanted"
      case '{ Some(${ Expr(4) }: Int) } => "some four"
      case '{ Option(${ Expr(n) }: Int) } => "option const " + n
      case '{ id[t]($a) } => "id t " + Type.show[t]
      case '{ List[t]($a, $b) } => "list t " + Type.show[t]
      case '{ List[t](${ Varargs(as) }*) } => "list t " + Type.show[t] + as.size
      case '{ ($l: List[t]).map($f: t => u) } => "map " + Type.show[t] + " " + Type.show[u]
      case '{ ($b: Box[t]).map($f) } => "boxmap " + Type.show[t]
      case '{ val x = id($a); x } => "val"
      case '{ ($l: List[Int]).foldLeft($z)($f) } => "fold " + z.show
      case '{ ($l: Seq[Int]).map($f) } => "seqmap"
      case _ => "other"
    Expr(r)

def nested[A](a: List[A]): Int = a.size
def twice[A](a: A)(b: A): A = b
def con[A](f: A => Unit): Int = 0
def over(a: Int): Int = 1
def over(a: String): Int = 2
object Obj:
  val name = "o"
  def gen[A](a: A): A = a

object Selections:
  inline def m(inline x: Any): String = ${ impl('x) }
  def impl(x: Expr[Any])(using Quotes): Expr[String] =
    def s(e: Expr[Any]): String = e.show
    val r = x match
      case '{ ($h: Int) :: ($t: List[Int]) } => "cons " + s(h) + " " + s(t)
      case '{ $h :: ($t: List[Any]) } => "cons any " + s(h) + " " + s(t)
      case '{ ($l: List[t]).size } => "size " + Type.show[t]
      case '{ ($l: List[t]).map($f: t => u) } => "map " + Type.show[t] + " " + Type.show[u]
      case '{ ($o: Option[t]).getOrElse($d) } => "orElse " + Type.show[t] + " " + s(d)
      case '{ ($p: (a, b))._1 } => "_1 " + Type.show[a] + " " + Type.show[b]
      case '{ ($b: Box[t]).a } => "a " + Type.show[t]
      case '{ nested($l: List[t]) } => "nested " + Type.show[t]
      case '{ new Box[t]($a) } => "new box " + Type.show[t]
      case '{ twice($a)($b) } => "twice " + s(a) + " " + s(b)
      case '{ con($f) } => "con"
      case '{ over($a: Int) } => "over int"
      case '{ over($a: String) } => "over string"
      case '{ Obj.gen($a) } => "gen " + s(a)
      case '{ Obj.name } => "name"
      case '{ (x: Int) => $b(x): Int } => "lambda int"
      case '{ (x: t) => $b(x): u } => "lambda " + Type.show[t] + " " + Type.show[u]
      case '{ val v: t = $a; $b(v): u } => "val " + Type.show[t] + " " + Type.show[u]
      case '{ ($a: Seq[t]) ++ ($b: Seq[u]) } => "++ " + Type.show[t] + " " + Type.show[u]
      case '{ ($a: String) + $b } => "str+ " + s(b)
      case '{ ($a: Int) == ($b: Int) } => "== int"
      case '{ ($a: t) == $b } => "== " + Type.show[t]
      case '{ List(1, "a") } => "lits"
      case '{ List($a, 2.0) } => "lit2.0 " + s(a)
      case '{ List(${ Expr(3) }: Int, $b) } => "expr3 " + s(b)
      case '{ List(Obj.name) } => "list name"
      case '{ Map.empty[k, v] } => "empty " + Type.show[k] + " " + Type.show[v]
      case '{ Right($a) } => "right " + s(a)
      case '{ List.newBuilder } => "builder"
      case '{ $f: (a => b) } => "fun " + Type.show[a] + " " + Type.show[b]
      case _ => "other"
    Expr(r)

trait Sink[-A]
type Reversed[A, B] = B => A
def least[A >: String](f: A => Int): Int = 0
def leastSink[A >: String](s: Sink[A]): Int = 0
def leastBoth[A >: String](f: A => A): Int = 0

object Variances:
  inline def m(inline x: Any): String = ${ impl('x) }
  def impl(x: Expr[Any])(using Quotes): Expr[String] =
    Expr(List(
      x match { case '{ $f: (a => b) } => "1 " + Type.show[a] + " " + Type.show[b]; case _ => "-" },
      x match { case '{ $f: Function1[a, b] } => "2 " + Type.show[a] + " " + Type.show[b]; case _ => "-" },
      x match { case '{ id($f: (a => b)) } => "3 " + Type.show[a] + " " + Type.show[b]; case _ => "-" },
      x match { case '{ ($f: (a => b)).toString } => "4 " + Type.show[a] + " " + Type.show[b]; case _ => "-" },
      x match { case '{ $f: Ordering[a] } => "5 " + Type.show[a]; case _ => "-" },
      x match { case '{ ($a: Seq[t]) ++ ($b: Seq[u]) } => "6 " + Type.show[t] + " " + Type.show[u]; case _ => "-" },
    ).mkString("; "))
  def tyImpl[T: Type](using Quotes): Expr[String] = Type.of[T] match
    case '[a => b] => Expr(Type.show[a] + " " + Type.show[b])
    case _ => Expr("no")
  inline def ty[T]: String = ${ tyImpl[T] }

  inline def alias[T]: String = ${ aliasImpl[T] }
  def aliasImpl[T: Type](using Quotes): Expr[String] = Type.of[T] match
    case '[Reversed[a, b]] => Expr("reversed " + Type.show[a] + " " + Type.show[b])
    case '[Sink[a | String]] => Expr("sink " + Type.show[a])
    case _ => Expr("no")

  inline def open(inline x: Any): String = ${ openImpl('x) }
  def openImpl(x: Expr[Any])(using Quotes): Expr[String] = x match
    case '{ least($f) } => Expr("least")
    case '{ leastSink($s) } => Expr("least sink")
    case '{ leastBoth($f) } => Expr("least both")
    case _ => Expr("no")
