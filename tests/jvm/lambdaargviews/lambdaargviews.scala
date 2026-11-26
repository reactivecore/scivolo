// Overloaded calls whose arguments hold lambdas without parameter types, retried with a view on
// the qualifier after no alternative applies.
import scala.language.implicitConversions

class V(val i: Int):
  def +(o: Option[Long]): String = s"optL ${o.map(_ + 1L)}"
  def +(o: List[Long]): String = s"listL ${o.sum}"
  def *(b: Byte): String = s"byte $b"
  def *(b: Boolean): String = s"bool $b"
  def -(d: Double): String = s"double $d"
  def -(s: Seq[Char]): String = s"seq $s"

given Conversion[Int, V] = V(_)

@main def lambdaargviews(): Unit =
  println(1 + Option.empty)
  println(1 + List.empty)
  println(1 + Nil.map(identity))
  val f: Int => Int = _ + 1
  println(1 + Option(f).map(g => g(2).toLong))
  println(1 + Option(f).map(g => g(2)).map(_.toLong))
  println(1 + List(1, 2).map(x => x * 2L))
  println(2 - List('a', 'b').map(c => c.toUpper))
