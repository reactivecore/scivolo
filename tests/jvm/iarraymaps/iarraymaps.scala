case class Ref[T](name: String)

object iarraymaps:
  def main(args: Array[String]): Unit =
    val names: IArray[String] = IArray("a", "b")
    val m: Map[String, Ref[?]] = names.map { s => (s, Ref(s)) }.toMap
    println(m)
