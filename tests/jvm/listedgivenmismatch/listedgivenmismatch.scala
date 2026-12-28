import scala.compiletime.testing.{Error, typeCheckErrors}

class Env[-R, +A]
def no[R](using Ordering[R]): String = "a"
def args[R](x: Int)(implicit o: Ordering[R], d: DummyImplicit): String = "a"
def two[R](using Ordering[R])(using DummyImplicit): String = "a"
def fits[R](using Ordering[R]): Env[Any, Unit] = new Env[Any, Unit]

object listedgivenmismatch {
  def show(errors: List[Error]): Unit = println(errors.map(e => (e.message, e.column, e.kind)))

  def main(argv: Array[String]): Unit = {
    show(typeCheckErrors("def g[R]: Env[Int & R, Unit] = no[Int & R]"))
    show(typeCheckErrors("def g[R]: Env[Int & R, Unit] = args[Int & R](1)"))
    show(typeCheckErrors("def g: Env[Int, Unit] = two[Int]"))
    show(typeCheckErrors("def g: Env[Int, Unit] = no[Int].length"))
    show(typeCheckErrors("val x: Int = { val y = 1; no[String] }"))
    show(typeCheckErrors("def f(e: Env[Int, Unit]) = e; f(no[Int])"))
    show(typeCheckErrors("def g[R]: Env[Int & R, Unit] = fits[Int & R]"))
  }
}
