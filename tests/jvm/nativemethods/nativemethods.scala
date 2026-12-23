import java.lang.reflect.Modifier

class Natives:
  @native def n(): Int
  @native protected def p(x: Long): String
  def plain(): Int = 1

object Natives:
  @native def o(): Int

class Hidden:
  @native private def h(): Unit

object nativemethods:
  def show(c: Class[?], name: String): Unit =
    val m = c.getDeclaredMethods.find(_.getName == name).get
    println(s"$name ${Modifier.toString(m.getModifiers)}")

  def main(args: Array[String]): Unit =
    List("n", "p", "plain", "o").foreach(show(classOf[Natives], _))
    show(Natives.getClass, "o")
    show(classOf[Hidden], "h")
    val failed =
      try { new Natives().n(); "no error" }
      catch case e: UnsatisfiedLinkError => "UnsatisfiedLinkError"
    println(failed)
