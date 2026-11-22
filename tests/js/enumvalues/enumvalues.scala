object Color extends Enumeration {
  val Red, Green = Value
  val Blue = Value(10)
  val Pink = Value("pink")
  val Gray = Value(20, "gray")
}

class Fruits extends Enumeration {
  val Apple = Value
  val Pear = Value(5)
}

object Enumvalues {
  def main(args: Array[String]): Unit = {
    println(Color.values.toList)
    println(Color.withName("Green").id)
    println(Color.Blue.id + " " + Color.Gray)
    val fruits = new Fruits
    println(fruits.values.toList)
    println(fruits.withName("Pear").id)
  }
}
