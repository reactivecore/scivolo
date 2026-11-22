enum Color:
  case Red, Green, Blue

object Shapes:
  enum Shape:
    case Square, Circle

object Enumcases:
  def main(args: Array[String]): Unit =
    println(Color.Green)
    println(Color.Blue.ordinal)
    println(Color.values.length)
    println(Color.values.map(_.toString).mkString(","))
    println(Color.valueOf("Red"))
    println(Color.fromOrdinal(1))
    println(Color.values ne Color.values)
    println(Shapes.Shape.fromOrdinal(1))
