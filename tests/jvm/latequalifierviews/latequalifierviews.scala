import scala.language.implicitConversions

trait IntFun:
  def apply(x: Int): Int

class Box(val n: Int):
  def plus(x: Int): Int = n + x
  def big(x: Long): Long = n + x
  def named(x: Int): String = s"member $x"
  def longs(xs: List[Long]): String = s"member longs ${xs.sum}"
  def sam(f: IntFun): String = s"member sam ${f(n)}"
  def over(x: Int): String = s"over int $x"
  def over(x: Boolean): String = s"over bool $x"
  def pick(xs: List[Long]): String = s"member pick ${xs.sum}"
  def pick(xs: List[Long], y: Int): String = s"member pick ${xs.sum} $y"

object Box:
  implicit def toWide(b: Box): Wide = Wide(b)

class Wide(b: Box):
  def plus(s: String): String = s"wide $s"
  def big(s: String): String = s"wide big $s"
  def longs(xs: List[Int]): String = s"view longs ${xs.sum}"
  def sam(f: Int => Int): String = s"view sam ${f(2)}"
  def over(s: String): String = s"wide over $s"
  def pick(xs: List[Int]): String = s"view pick ${xs.sum}"

extension (b: Box)
  def named(s: String): String = s"extension $s"

implicit class Rich(i: Int):
  def maxi(s: String): String = s"rich $s"

@main def latequalifierviews =
  val b = Box(1)
  println((b.plus(2), b.plus("a"), b.big(5), b.big("s")))
  println((b.named(6), b.named("e"), b.over(1), b.over("o")))
  println((b.longs(List(1, 2)), b.sam((x: Int) => x + 10), b.pick(List(3, 4))))
  println((1.max(2), 3.maxi("m"), BigInt(7) % 2))
