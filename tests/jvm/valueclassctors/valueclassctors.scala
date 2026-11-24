final class V private (val x: Int) extends AnyVal
object V:
  def apply(x: Int): V = new V(x)

final class W protected (val s: String) extends AnyVal

object Test:
  def main(args: Array[String]): Unit =
    val ctors = classOf[V].getDeclaredConstructors.map(c => java.lang.reflect.Modifier.toString(c.getModifiers))
    val wctors = classOf[W].getDeclaredConstructors.map(c => java.lang.reflect.Modifier.toString(c.getModifiers))
    println(s"${V(1).x} ${ctors.mkString(",")} ${wctors.mkString(",")}")
