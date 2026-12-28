import scala.language.implicitConversions

enum Ty[T] { case TInt extends Ty[Int] }
import Ty.TInt

class Show[-A](val s: String)
object Show extends LowShow { given int: Show[Int] = Show("int") }
trait LowShow { given any: [T] => Show[T] = Show("any") }

object Imported { given int: Show[Int] = Show("imported") }

class Ord[A](val s: String)

class Box[A](val s: String)
object Box {
  given ofOrd: [A] => (o: Ord[A]) => Box[A] = Box("box of " + o.s)
  implicit def text[A](b: Box[A])(implicit o: Ord[A]): String = "text by " + o.s
  extension [A](b: Box[A])(using o: Ord[A]) def direct: String = "direct by " + o.s
  given ops: [A] => (o: Ord[A]) => Ops[A] {
    extension (b: Box[A]) def contained: String = "contained by " + o.s
  }
}
trait Ops[A] { extension (b: Box[A]) def contained: String }

/** Givens of the implicit scope of a type do not know what the case tells about `X`. */
def ofType[X](t: Ty[X]): String = {
  val before = summon[Show[X]].s
  val inside = t match { case TInt => summon[Show[X]].s + " " + summon[Show[Int]].s }
  s"$before $inside ${summon[Show[X]].s}"
}

/** Givens of the context do. */
class Lexical {
  given member: Show[Int] = Show("member")
  def ofMember[X](t: Ty[X]): String = t match { case TInt => summon[Show[X]].s }
}
def ofParam[X](t: Ty[X])(using p: Show[Int]): String = t match { case TInt => summon[Show[X]].s }
def ofImport[X](t: Ty[X]): String = {
  import Imported.given
  t match { case TInt => summon[Show[X]].s }
}
def ofBlock[X](t: Ty[X]): String = t match {
  case TInt =>
    given local: Show[Int] = Show("local")
    summon[Show[X]].s
}

/** What a given of the implicit scope takes is searched with the knowledge of the case. */
def nested[X](t: Ty[X], b: Box[X])(using Ord[Int]): List[String] = t match {
  case TInt =>
    val converted: String = b
    List(summon[Box[X]].s, converted, b.direct, b.contained)
}

/** A type parameter of a given fits whatever its bounds, that of a conversion method within them. */
class Item[A](val s: String)
object Item extends LowItem {
  given bounded: [T <: Int] => Item[T] = Item("bounded")
  given pair: [T] => Item[(T, Int)] = Item("pair")
  given applied: [F[_] <: List[?]] => Item[F[Int]] = Item("applied")
  implicit def method[T <: Int](i: Item[T]): Result = Result("bounded method")
  given value: [T <: Int] => Conversion[Item[T], Size] = _ => Size("bounded value")
  extension [T <: Int](i: Item[T]) def ext: String = "bounded extension"
}
trait LowItem {
  given any: [T] => Item[T] = Item("any")
  implicit def anyMethod[T](i: Item[T]): Result = Result("any method")
  given anyValue: [T] => Conversion[Item[T], Size] = _ => Size("any value")
}
class Result(val s: String)
class Size(val s: String)
def bounds[X](t: Ty[X], i: Item[X]): List[String] = t match {
  case TInt =>
    val result: Result = i
    val size: Size = i
    val givens = List(summon[Item[X]], summon[Item[(X, X)]], summon[Item[(X, Int)]], summon[Item[List[X]]])
    givens.map(_.s) ++ List(result.s, size.s, i.ext)
}

/** Of two conversions with a `plus`, the one whose `plus` takes the `X` known to be `Int`. */
class Adds
object Adds {
  implicit def ints(a: Adds): AddsInt = AddsInt()
  implicit def strings(a: Adds): AddsString = AddsString()
}
class AddsInt { def plus(i: Int): String = "plus int" }
class AddsString { def plus(s: String): String = "plus string" }
def ambiguous[X](t: Ty[X], x: X): String = t match { case TInt => Adds().plus(x) }

/** Givens of a companion inside the method do not know the bounds around the body. */
def inBody[In, L, M >: L <: In](l: L): String = {
  class Local[+A](val s: String)
  object Local extends LowLocal { given low: Local[L] = Local("L") }
  trait LowLocal { given any: [T] => Local[T] = Local("any") }
  summon[Local[In]].s
}

object typescopegivens {
  def main(args: Array[String]): Unit = {
    println(ofType(TInt))
    println(Lexical().ofMember(TInt))
    println(ofParam(TInt)(using Show("param")))
    println(ofImport(TInt))
    println(ofBlock(TInt))
    nested(TInt, Box[Int]("b"))(using Ord("int")).foreach(println)
    println(bounds(TInt, Item[Int]("i")))
    println(ambiguous(TInt, 1))
    println(inBody[Any, Int, Int](1))
  }
}
