enum Ty[T] {
  case TInt extends Ty[Int]
  case TString extends Ty[String]
  case TBox extends Ty[Box]
  case TList[A](of: Ty[A]) extends Ty[List[A]]
  case TFun extends Ty[Int => String]
  case TArr extends Ty[Array[Int]]
  case TPair[A, B](a: Ty[A], b: Ty[B]) extends Ty[(A, B)]
}
import scala.language.implicitConversions
import Ty.*
case class Box(var value: Int) { def twice: Int = value * 2; def apply(i: Int): Int = value + i }
object Box { implicit def toView(b: Box): View = new View(b); given Conversion[Box, Other] = b => new Other(b) }
class View(b: Box) { def view = b.value }
class Other(b: Box) { def other = b.value + 1 }
class Meters(val v: Int) extends AnyVal {
  def twice: Int = v * 2
  def add(o: Meters): Meters = new Meters(v + o.v)
  def apply(i: Int): Int = v + i
}
object Meters { extension (m: Meters) def ex: Int = m.v + 100; implicit class Ops(m: Meters) { def op: String = m.v + "m" } }
enum Prim[T] {
  case PMeters extends Prim[Meters]
  case PInt extends Prim[Int]
  case PChar extends Prim[Char]
  case PBool extends Prim[Boolean]
  case PUnit extends Prim[Unit]
}
trait Animal { def name: String }
class Dog extends Animal { def name = "dog"; def bark = "wau" }
enum Sub[T] { case IsDog[D <: Dog]() extends Sub[D]; case Up extends Sub[Dog] }
extension (i: Int) def ext: Int = i + 100
extension (b: Box) def boxed: Int = b.value

class Counter(var n: Int) {
  def +=(i: Int): Unit = n += i
  def +(i: Int): Counter = new Counter(n + 100 * i)
}
enum Mut[T] {
  case MInt extends Mut[Int]
  case MCounter extends Mut[Counter]
  case MBuffer extends Mut[collection.mutable.ListBuffer[Int]]
}
class Ref[A](var a: A)

object gadtmembers {
  def assigned[A](m: Mut[A], r: Ref[A], a: A): Any = m match {
    case Mut.MInt => r.a += 7; r.a
    case Mut.MCounter => r.a += 7; a += 1; (r.a.n, a.n)
    case Mut.MBuffer => r.a += 7; a ++= List(3); a
  }
  def member[A](t: Ty[A], a: A): Any = t match {
    case TInt => a.toDouble
    case TString => a.length
    case TBox => a.twice + a.value
    case TList(_) => a.size
    case TFun => a(3)
    case TArr => a.length + a(0)
    case TPair(_, _) => a._1
  }
  def operators[A](t: Ty[A], a: A, b: A): Any = t match {
    case TInt => a + 1 * 2
    case TString => a + "x"
    case TBox => a.value = 9; a(1)
    case TList(_) => a.head
    case TArr => a(0) = 5; a(0)
    case _ => a == b
  }
  def both[A](t: Ty[A], a: A, b: A): Any = t match {
    case TInt => (a + b, a < b, -a, a.max(b), a.ext, 1 + a, a.toString)
    case TString => (a.charAt(0), a.reverse, a + b, a * 2)
    case TBox => (a.copy(value = 3), a.boxed)
    case TList(_) => a.map(x => x) ++ a.take(1)
    case _ => ()
  }
  def bounded[A <: Animal](s: Sub[A], a: A): String = s match {
    case Sub.IsDog() => a.bark + a.name
    case Sub.Up => a.bark
  }
  def path[A](t: Ty[A], a: A): Any = t match {
    case TInt => { val b = a; b.toLong }
    case TString => { def c: A = a; c.length }
    case _ => List(a).head
  }
  def conv[A](t: Ty[A], a: Option[A]): Any = t match {
    case TInt => a.get.toLong
    case TString => a.map(_.length)
    case TBox => a.get.value
    case _ => a.sum0
  }
  extension [A](o: Option[A]) def sum0: Int = o.size

  def viewed[A](t: Ty[A], a: A): Any = t match {
    case TBox => (a.view, a.other)
    case TInt => (a.toChar, a to 3, a.toByte)
    case _ => ()
  }
  class Holder[A](t: Ty[A], a: A) {
    def run: Any = t match { case TInt => a.toLong; case _ => a.toString }
  }

  def unboxed[A](p: Prim[A], a: A, b: A, l: List[A]): Any = p match {
    case Prim.PMeters => (a.twice, a.v, a.add(b).v, a(2), a.ex, a.op, l.head.twice, l.map(_.v), a == b)
    case Prim.PInt => (a + b, a.toDouble, l.head.toLong, a == b)
    case Prim.PChar => (a.toInt, a.isDigit, a + 1)
    case Prim.PBool => (!a, a && b, if a then 1 else 2)
    case Prim.PUnit => a.toString
  }
  def reboxed[A](p: Prim[A], a: A): A = p match {
    case Prim.PMeters => { val m: Meters = a; val r: A = new Meters(m.twice); r }
    case Prim.PInt => { val r: A = a + 1; r }
    case _ => a
  }
  class Cell[A](p: Prim[A], var a: A) {
    def run: Any = p match {
      case Prim.PMeters => { a = new Meters(a.twice); a.twice }
      case Prim.PInt => { a = a + 1; a.toLong }
      case _ => a
    }
  }

  def main(args: Array[String]): Unit = {
    println(member(TInt, 1))
    println(member(TString, "abc"))
    println(member(TBox, Box(2)))
    println(member(TList(TInt), List(1, 2)))
    println(member(TFun, (i: Int) => "f" + i))
    println(member(TArr, Array(4, 5)))
    println(member(TPair(TInt, TString), (7, "s")))
    println(operators(TInt, 1, 2))
    println(operators(TString, "a", "b"))
    println(operators(TBox, Box(2), Box(3)))
    println(operators(TList(TInt), List(1), Nil))
    println(operators(TArr, Array(1), null))
    println(both(TInt, 1, 2))
    println(both(TString, "ab", "c"))
    println(both(TBox, Box(1), Box(2)))
    println(both(TList(TInt), List(1), List(2)))
    println(bounded(Sub.IsDog[Dog](), new Dog))
    println(bounded(Sub.Up, new Dog))
    println(path(TInt, 1))
    println(path(TString, "abc"))
    println(conv(TInt, Some(3)))
    println(conv(TString, Some("abc")))
    println(conv(TBox, Some(Box(4))))
    println(viewed(TBox, Box(5)))
    println(viewed(TInt, 65))
    println(new Holder(TInt, 7).run)
    println(unboxed(Prim.PMeters, new Meters(3), new Meters(4), List(new Meters(5))))
    println(unboxed(Prim.PInt, 3, 4, List(5)))
    println(unboxed(Prim.PChar, '1', '2', Nil))
    println(unboxed(Prim.PBool, true, false, Nil))
    println(unboxed(Prim.PUnit, (), (), Nil))
    println(reboxed(Prim.PMeters, new Meters(3)).v)
    println(reboxed(Prim.PInt, 3))
    println(new Cell(Prim.PMeters, new Meters(3)).run)
    println(new Cell(Prim.PInt, 3).run)
    println(assigned(Mut.MInt, new Ref(1), 1))
    val counter = new Counter(1)
    println(assigned(Mut.MCounter, new Ref(counter), counter))
    val buffer = collection.mutable.ListBuffer(1)
    println(assigned(Mut.MBuffer, new Ref(buffer), buffer))
  }
}
