// refused: the typer does not support concrete class with an unimplemented member
abstract class A { def f: Int }
class B extends A

object Unimplementedmember {
  def main(args: Array[String]): Unit = println(new B)
}
