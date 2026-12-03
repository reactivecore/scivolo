package enumfields

enum Planet(val mass: Double, radius: Double) extends java.lang.Enum[Planet]:
  private val k = radius * 2
  val m = 1
  def g = k
  case Mercury extends Planet(3.3e23, 1.0)
  case Earth extends Planet(5.97e24, 2.0)
