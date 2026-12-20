case class Top(v: Int)

object Objects {
  class In
  def inside: String = Macros.prefix[In]
}

object Values extends Enumeration { val A = Value("a") }

@main def ownerprefixes(): Unit = {
  println(Macros.prefix[Top])
  println(Objects.inside)
  println(Macros.prefix[Objects.In])
  println(Macros.prefix[Values.Value])
  println(Macros.prefix[String])
  println(Macros.prefix[scala.util.Random])
  println(Macros.rebuilt(new Top(1)))
}
