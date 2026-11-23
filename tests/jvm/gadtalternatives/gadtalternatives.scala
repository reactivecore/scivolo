object gadtalternatives {
  class Untyped
  class Typed extends Untyped
  abstract class Tree[+T <: Untyped]
  class WithoutType[+T <: Untyped] extends Tree[T]
  class TypeTree extends Tree[Typed]
  class Ident[+T <: Untyped](val name: String) extends Tree[T]

  def suppressed[T <: Untyped](tree: Tree[T]): Boolean = tree match {
    case _: WithoutType[?] | _: TypeTree => true
    case _ => false
  }

  def main(args: Array[String]): Unit = {
    println(suppressed(new WithoutType[Untyped]))
    println(suppressed(new TypeTree))
    println(suppressed(new Ident[Typed]("x")))
  }
}
