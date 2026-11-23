import scala.language.implicitConversions

case class Box[T](v: T)
object Box:
  extension [T](b: Box[T]) def get: T = { println("companion get"); b.v }
  extension [T](b: Box[T]) def same(x: T): T = { println("companion same"); x }

extension [T](b: Box[T]) def get: T = { println("in scope get"); b.v }

case class CBox[+T](v: T)
object CBox:
  extension [T](b: CBox[T]) def get: T = { println("companion cget"); b.v }

extension [T](b: CBox[T]) def get: T = { println("in scope cget"); b.v }

case class Wrap(n: Int)
case class Other(n: Int)
given Conversion[Wrap, Other] = w => Other(w.n + 100)

class Base
class Derived extends Base

object ImpA:
  extension [T](b: Box[T]) def put: T = { println("A put"); b.v }
object ImpB:
  extension (b: Box[Int]) def put: Long = { println("B put"); b.v + 10L }

def twice(f: Int => Int): Int = f(f(1))

class Cfg(val k: Int)
def withCfg(f: Cfg ?=> Int): Int = f(using Cfg(5))

extension [T](b: Box[T]) def same(x: T): T = { println("in scope same"); x }

def adaptedResults(): Unit =
  val o: Other = Box(Wrap(1)).get
  println(o)
  val u: Unit = Box(1).get
  println(u)
  println(twice(Box((x: Int) => x + 1).get))
  val f: Long => Long = Box(1L).same
  println(f(8))
  println(withCfg(Box(3).get))
  val xs: List[Any] = Box(List(1)).get
  println(xs)
  val b: Base = CBox(Derived()).get
  println(b.isInstanceOf[Derived])
  import ImpA.*
  import ImpB.*
  val l: Long = Box(1).put
  println(l)
