//> using scala 3.9.0
// VarHandles of fields: a lookup and accesses of a `Long` and a `String` variable.
import java.lang.invoke.{MethodHandles, VarHandle}

class Counter { @volatile var n: Long = 0L; @volatile var s: String = "a" }

object Counter {
  val N: VarHandle = MethodHandles
    .privateLookupIn(classOf[Counter], MethodHandles.lookup())
    .findVarHandle(classOf[Counter], "n", classOf[Long])
  val S: VarHandle = MethodHandles
    .privateLookupIn(classOf[Counter], MethodHandles.lookup())
    .findVarHandle(classOf[Counter], "s", classOf[String])
}

object fieldvarhandles {
  def main(args: Array[String]): Unit = {
    val c = new Counter
    Counter.N.getAndAdd(c, 5L)
    println(c.n)
    println(Counter.N.compareAndSet(c, 5L, 7L))
    println(c.n)
    println(Counter.S.getAndSet(c, "b"))
    println(c.s)
  }
}
