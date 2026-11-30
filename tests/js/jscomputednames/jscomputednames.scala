import scala.scalajs.js
import scala.scalajs.js.annotation._

object Names {
  final val MethodName = "myMethod"
}

class Counter(n: Int) extends js.Iterable[Int] {
  @JSName(js.Symbol.iterator)
  def jsIterator(): js.Iterator[Int] = js.Array((1 to n)*).jsIterator()
}

class Folded extends js.Object {
  @JSName(Names.MethodName)
  def bar(): Int = 42
}

object Jscomputednames {
  def main(args: Array[String]): Unit = {
    val iterable: js.Iterable[Int] = js.Array(1, 2, 3)
    val it = iterable.jsIterator()
    println(it.next().value)
    println(it.next().value)
    println(new Counter(3).toList)
    val folded = new Folded
    println(folded.bar())
    println(folded.asInstanceOf[js.Dynamic].myMethod())
    println(js.isUndefined(folded.asInstanceOf[js.Dynamic].bar))
  }
}
