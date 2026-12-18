import javaboundlib.{Calls, JavaBound}

object JavaBounds {
  def main(args: Array[String]): Unit = {
    val y: Cloneable & java.io.Serializable = new Cloneable with java.io.Serializable {}
    val j = new JavaBound
    println(Calls.foo(j, y))
    println(Calls.same(j, y) == y)
  }
}
