import scala.language.implicitConversions

trait Factory {
  type Elem
  implicit def elemFromInt(value: Int): Elem
  def withContent(capacity: Int, content: Elem*): String =
    s"capacity $capacity: ${content.mkString(",")}"
  def withContent(pos: Int, limit: Int, capacity: Int, content: Elem*): String =
    s"pos $pos limit $limit capacity $capacity: ${content.mkString(",")}"
}

object ByteFactory extends Factory {
  type Elem = Byte
  implicit def elemFromInt(value: Int): Elem = value.toByte
}

object NamedVarargOverloads {
  def main(args: Array[String]): Unit = {
    val factory = ByteFactory
    import factory._
    println(withContent(4, 1, 2))
    println(withContent(pos = 0, limit = 10, capacity = 10, 0x40, 0x49, 0xd8.toByte))
    println(withContent(capacity = 3, 7))
  }
}
