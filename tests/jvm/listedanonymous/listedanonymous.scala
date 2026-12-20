import scala.compiletime.testing.typeCheckErrors

trait Show[A]
object Show {
  given Show[Int] = new Show[Int] {}
  given [A](using Show[A]): Show[List[A]] = new Show[List[A]] {}
  given [A, B](using Show[A], Show[B]): Show[(A, B)] = new Show[(A, B)] {}
}
class Plain
trait Amb[A]
object Amb {
  given a: Amb[Int] = new Amb[Int] {}
  given b: Amb[Int] = new Amb[Int] {}
  given [A](using Amb[A]): Amb[List[A]] = new Amb[List[A]] {}
}
def sh[A](a: A)(using Show[A]): Int = 1
def two[A, B](a: A, b: B)(using Show[A], Show[B]): Int = 1
def amb[A](a: A)(using Amb[A]): Int = 1

@main def test(): Unit = {
  inline def show(inline code: String): Unit = {
    val errors = typeCheckErrors(code).map(_.message)
    println(errors.map(_.replace("\n", "|").split("[.]\\|").head).mkString(s"${errors.size}: ", " ## ", ""))
  }
  show("sh(new Plain)")
  show("sh(List(new Plain))")
  show("sh(List(List(new Plain)))")
  show("sh((1, new Plain))")
  show("sh((new Plain, new Plain))")
  show("two(new Plain, List(new Plain))")
  show("two(List(new Plain), List(new Plain))")
  show("sh(List(new Plain)); sh(List(1)); sh(List(\"\"))")
  show("val x: Int = sh(List(new Plain)) + 1; val y: String = x")
  show("amb(1)")
  show("summon[Show[List[Plain]]]")
}
