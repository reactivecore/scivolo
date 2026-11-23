enum Color extends java.lang.Enum[Color] {
  case Red, Green, Blue
}

enum Planet(val mass: Double) extends java.lang.Enum[Planet] {
  case Mercury extends Planet(3.3e23)
  case Earth extends Planet(5.97e24)
  override def toString: String = s"planet ${name()}"
}

object Javaenums {
  def main(args: Array[String]): Unit = {
    println(Color.Red)
    println(Color.Green.ordinal)
    println(Color.Blue.name())
    println(Color.values.toList)
    println(Color.valueOf("Blue"))
    println(Color.fromOrdinal(1))
    println(Color.Blue.compareTo(Color.Red))
    println(Planet.Earth.mass)
    println(Planet.Earth.ordinal)
    println(Planet.values.map(_.name).mkString(","))
    println(Planet.Mercury)
    try Color.valueOf("Pink")
    catch case e: IllegalArgumentException => println(e.getMessage)
  }
}
