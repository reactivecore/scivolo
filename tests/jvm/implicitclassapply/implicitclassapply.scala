import scala.language.implicitConversions

object Jar:
  object Wrapped:
    def apply(items: (String, Int)*): Wrapped =
      val w = Wrapped(StringBuilder())
      for (k, v) <- items do w.add(k, v)
      w

  implicit class Wrapped(val builder: StringBuilder):
    def add(k: String, v: Int): Unit = builder.append(s"$k=$v;")
    def underlying: StringBuilder = builder

object Both:
  object W:
    def apply(x: Int): String = "object apply Int"
  def W(x: Int): String = "method"

object implicitclassapply:
  def main(args: Array[String]): Unit =
    val pairs = Seq("a" -> 1, "b" -> 2)
    println(Jar.Wrapped.apply(pairs*).underlying)
    println(Jar.Wrapped.apply().underlying.length)
    println(Both.W.apply(1))
