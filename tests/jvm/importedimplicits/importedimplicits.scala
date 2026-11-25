import Later.given
import P.given
import Box.given
import S.given

trait Show[A]:
  def show(a: A): String
object Show:
  given Show[Char] = _ => "companion-char"

object Use:
  def a = summon[Show[Int]].show(1)
  def b = summon[Show[String]].show("")
  def c = summon[CanEqual[P, P]] != null
  def d = summon[Show[Box]].show(Box(4))
  def e = summon[Show[Long]].show(1L)

object Later:
  export Base.given
  export Base2.lng
  given Show[String] = _ => "later-string"

object Base:
  given Show[Int] = _ => "base-int"
  implicit val bl: Show[Long] = _ => "base-long"

object Base2:
  given lng: Show[Long] = _ => "base2-long"

case class P(i: Int) derives CanEqual

class Box(val n: Int)
object Box:
  given Show[Box] = b => s"box${b.n}"

class Parent(val s: String)

object S extends Parent(summon[Show[Char]].show('c')):
  given Show[Double] = _ => "s-double"

object Fwd:
  given fi: Show[Int] = _ => "fwd-int"
  given fb: Show[Boolean] = _ => "fwd-bool"
  implicit val fl: Show[Long] = _ => "fwd-long"

object Self:
  import Self.given
  val a = summon[Show[Byte]].show(1)
  given Show[Byte] = _ => "self-byte"
  val b = summon[Show[Byte]].show(1)

object Sel:
  def wild = { import Fwd.*; summon[Show[Long]].show(1L) }
  def givs = { import Fwd.given; summon[Show[Long]].show(1L) + summon[Show[Boolean]].show(true) }
  def bounded = { import Fwd.given Show[Boolean]; summon[Show[Boolean]].show(true) }
  def renamed = { import Fwd.{fi as other, given}; summon[Show[Int]].show(1) + other.show(2) }
  def excluded = { import Fwd.{fi as _, given}; summon[Show[Int]].show(1) }
  def named = { import Fwd.fb; summon[Show[Boolean]].show(false) }

object Nested:
  import Fwd.given
  def outer =
    val x = summon[Show[Int]].show(1)
    def inner =
      import Base.given
      summon[Show[Long]].show(2L)
    x + inner + summon[Show[Long]].show(3L)

@main def importedimplicits =
  println(Use.a + " " + Use.b + " " + Use.c + " " + Use.d + " " + Use.e)
  println(summon[Show[Int]].show(2) + " " + summon[Show[Long]].show(2L))
  println(S.s + " " + summon[Show[Double]].show(1.0))
  println(Self.a + " " + Self.b)
  println(Sel.wild + " " + Sel.givs + " " + Sel.bounded)
  println(Sel.renamed + " " + Sel.excluded + " " + Sel.named)
  println(Nested.outer)
