enum Planet(val mass: Double, val r: Double) extends java.lang.Enum[Planet] {
  case Mercury extends Planet(
    3.3e23,
    2.4e6
  )
  case Earth
      extends Planet(5.97e24,
        6.37e6)
}

enum Color extends java.lang.Enum[Color] {
  case Red, Green
  case Blue
}

object javaenumspans {
  def main(args: Array[String]): Unit = {
    println(Planet.Earth.mass)
    println(Planet.values.map(_.name).mkString(","))
    println(Color.Blue.ordinal)
  }
}
