/** Private members of parents, and types, named as members the compiler adds to case classes, objects and
  * enums. */
trait P {
  private def productArity = 3
  private def productPrefix = "q"
  private def canEqual(a: Any) = false
  private def ordinal = 5
  def parts = (productArity, productPrefix, ordinal)
}
abstract class V { private val productArity = 7; def arity = productArity }
case class Point(x: Int) extends P
case object Origin extends P
case class Wide(x: Int, y: Int) extends V
enum Color extends P { case Red, Blue; case Mix(i: Int) }
enum Level { case Low, High; type ordinal = Int; def next: ordinal = ordinal + 1 }

@main def synthesizednames(): Unit = {
  println((Point(1).parts, Point(1).productArity, Point(1).productPrefix, Point(1) == Point(1)))
  println((Origin.parts, Origin.productArity, Origin))
  println((Wide(1, 2).arity, Wide(1, 2).productArity))
  println((Color.Blue.parts, Color.Blue.ordinal, Color.Mix(1).ordinal, Color.Mix(1)))
  println(Level.High.next)
}
