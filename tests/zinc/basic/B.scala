package sub

class B extends A:
  def h(s: Shape): Int = s match
    case Circle(r) => g(f(r))

object Main:
  def main(args: Array[String]): Unit =
    println(B().h(Circle(3)))
    println(List(A(), B()).min.f(1))
