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
trait Animal { def name: String }
class Dog extends Animal { def name = "dog"; def bark = "wau" }
enum Sub[T] { case IsDog[D <: Dog]() extends Sub[D]; case Up extends Sub[Dog] }
extension (i: Int) def ext: Int = i + 100
extension (b: Box) def boxed: Int = b.value

object gadtmembers {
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
  }
}
