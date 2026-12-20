import scala.compiletime.testing.typeCheckErrors

sealed trait NotEnum
def names[A <: scala.reflect.Enum]: Int = 1
trait HasM { def m: scala.collection.mutable.Buffer[java.util.List[java.lang.reflect.Method]] }

@main def test(): Unit = {
  inline def show(inline code: String): Unit =
    println(typeCheckErrors(code).map(_.message).mkString("\n").replace("\n", "|"))
  show("names[NotEnum]")
  show("val a: scala.collection.mutable.ListBuffer[Int] = 1")
  show("val a: Int = scala.util.Try(1)")
  show("val a: Int = scala.util.Success(1)")
  show("scala.util.Try(1).foo")
  show("new HasM {}")
  show("val a: Int = scala.collection.immutable.ListMap")
  show("val a: scala.collection.Iterator[Int] = (1: Int)")
  show("val a: java.lang.reflect.Method = (1: Int)")
  show("val a: scala.collection.immutable.Seq[Int] = (1: Int)")
  show("val a: scala.collection.Seq[Int] = (1: Int)")
  show("val a: scala.util.Either[Int, Int] = (1: Int)")
  show("val a: Either[Int, Int] = (1: Int)")
  show("val a: scala.math.BigDecimal = (\"\": String)")
  show("val a: scala.math.Ordering[Int] = (\"\": String)")
  show("import scala.util.*; val a: Try[Int] = 1")
  show("summon[scala.util.Try[Int]]")
  show("val f: scala.util.Try[Int] => Int = (x: Int) => 1")
  show("def f(x: scala.util.Try[Int]): Int = 1; f(1)")
}
