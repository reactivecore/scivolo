import java.util.ResourceBundle

/** Library methods of the overlay (ADR 0009) that Scala Native 0.5.13 leaves out or stubs; the
 * bundle's property file is in `res`, on the class path. */
class Outer {
  class Inner
}

object overlay {
  def main(args: Array[String]): Unit = {
    println(classOf[Outer#Inner].getCanonicalName)
    val runtime = Runtime.getRuntime
    println(runtime.maxMemory() >= runtime.totalMemory() && runtime.totalMemory() > 0)
    println(runtime.freeMemory())
    println(Thread.currentThread().getStackTrace()(0).getMethodName)
    println(ResourceBundle.getBundle("greetings").getString("hello"))
  }
}
