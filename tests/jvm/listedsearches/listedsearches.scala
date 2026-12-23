import scala.compiletime.testing.typeCheckErrors
trait Show[A]
object Show:
  given i: Show[Int] = new Show[Int] {}
  given l[A](using Show[A]): Show[List[A]] = new Show[List[A]] {}
trait Amb[A]
object Amb:
  given a: Amb[Int] = new Amb[Int] {}
  given b: Amb[Int] = new Amb[Int] {}
  given l[A](using Amb[A]): Amb[List[A]] = new Amb[List[A]] {}
class Plain
def sh[A](a: A)(using s: Show[A]): Int = 1
def amb[A](a: A)(using s: Amb[A]): Int = 1
def first(code: Seq[scala.compiletime.testing.Error]): Unit =
  code.foreach(e => println(s"${e.column}: ${e.message}\n--"))
@main def test(): Unit =
  first(typeCheckErrors("amb(List(1))"))
  first(typeCheckErrors("val s: Show[List[Plain]] = summon"))
  first(typeCheckErrors("List(1).map(x => sh(List(new Plain)))"))
  first(typeCheckErrors("List(1).map(x => sh(new Plain))"))
  first(typeCheckErrors("val a: Int = scala.collection.mutable.ListBuffer(1)"))
