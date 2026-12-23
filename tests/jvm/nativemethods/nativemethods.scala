import java.lang.reflect.Modifier

class Natives:
  @native def n(): Int
  @native protected def p(x: Long): String
  def plain(): Int = 1

object nativemethods:
  def main(args: Array[String]): Unit =
    for name <- List("n", "p", "plain") do
      val m = classOf[Natives].getDeclaredMethods.find(_.getName == name).get
      println(s"$name ${Modifier.toString(m.getModifiers)}")
    val failed =
      try { new Natives().n(); "no error" }
      catch case e: UnsatisfiedLinkError => "UnsatisfiedLinkError"
    println(failed)
