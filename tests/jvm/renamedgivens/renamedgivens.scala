import scala.language.implicitConversions

class Absent
case class K(s: String)
class A

object P1 {
  given x: K = K("p1")
  implicit def view(a: A): String = "view p1"
}
object P2 {
  given x: K = K("p2")
  implicit def view(a: A): String = "view p2"
}
object P3 { given y: K = K("p3") }
object Unfit { given x(using Absent): K = K("unfit") }
object Old { implicit val x: K = K("old") }

class O1 { extension (a: A) def named: String = "ext p1" }
class O2 { extension (a: A) def named: String = "ext p2" }
object E1 {
  given ops: O1 = O1()
  given conv: Conversion[A, Int] = _ => 1
}
object E2 {
  given ops: O2 = O2()
  given conv: Conversion[A, Int] = _ => 2
}

/** Imported givens hide each other by the names they are defined with. */
object renamedgivens {
  def separate: K = { import P1.x as a; import P2.x as b; summon[K] }
  def oneImport: K = { import P1.x as a, P2.x as b; summon[K] }
  def sameName: K = { import P1.x as a, P2.x as a; summon[K] }
  def twice: K = { import P1.{x as a}, P1.{x as b}; summon[K] }
  def wildcardThenNamed: K = { import P1.given; import P2.x as b; summon[K] }
  def namedThenWildcard: K = { import P1.x as a; import P2.given; summon[K] }
  def oldThenNamed: K = { import Old.*; import P2.x as b; summon[K] }
  def namedThenUnfit: K = { import P1.x as a; import Unfit.given; summon[K] }
  def localThenNamed: K = { given x: K = K("local"); import P2.x as b; summon[K] }
  def namedThenLocal: K = { import P2.x as b; given x: K = K("local"); summon[K] }
  def renamedAsOther: K = { import P3.y as x; import P1.{x as a, given}; summon[K] }
  def innerOtherName: K = {
    import P1.x as a
    def inner: K = { given a(using Absent): K = K("unfit"); summon[K] }
    inner
  }
  def views: String = { import P1.view as a; import P2.view as b; val s: String = new A; s }
  def conversions: Int = { import E1.conv as a; import E2.conv as b; val i: Int = new A; i }
  def extensions: String = { import E1.ops as a; import E2.ops as b; (new A).named }

  def main(args: Array[String]): Unit = {
    println(List(separate, oneImport, sameName, twice).map(_.s))
    println(List(wildcardThenNamed, namedThenWildcard, oldThenNamed, namedThenUnfit).map(_.s))
    println(List(localThenNamed, namedThenLocal, renamedAsOther, innerOtherName).map(_.s))
    println(List(views, conversions, extensions))
  }
}
