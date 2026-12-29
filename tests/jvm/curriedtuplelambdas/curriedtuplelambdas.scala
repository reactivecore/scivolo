type Row = (a: Int, b: String)

trait Sam:
  def run(row: Row): Int

object Curried:
  def m(f: ((Int, Int)) => Row => Int): Int = f((1, 2))((a = 3, b = "xx"))
  def m(f: String): Int = 0

object ToSam:
  def m(f: ((Int, Int)) => Sam): Int = f((1, 2)).run((a = 3, b = "xx"))
  def m(f: (Int, Int, Int) => Int): Int = f(1, 2, 3)

object ToPartial:
  def m(f: ((Int, Int)) => PartialFunction[Row, Int]): Int = f((1, 2))((a = 3, b = "xx"))
  def m(f: String): Int = 0

object Untupled:
  def m(f: ((Int, Int)) => (Int, String) => Int): Int = f((1, 2))(3, "xx")
  def m(f: String): Int = 0

object ByArity:
  def m(f: (Int, Int) => Int => Int): String = "two parameters"
  def m(f: ((Int, Int)) => Row => Int): String = "a tuple"

@main def curriedtuplelambdas =
  println(Curried.m((a, b) => (c, d) => a + b + c + d.length))
  println(Curried.m((a: Int, b) => (c, d: String) => a + b + c + d.length))
  println(Curried.m((a, b) => { val sum = a + b; (c, d) => sum + c + d.length }))
  println(Curried.m((a, b) => { case (c, d) => a + b + c + d.length }))
  println(Curried.m((_, _) => (c, _) => c))
  println(ToSam.m((a, b) => (c, d) => a + b + c + d.length))
  println(ToSam.m((a, b, c) => a + b + c))
  println(ToPartial.m((a, b) => (c, d) => a + b + c + d.length))
  println(Untupled.m((a, b) => (c, d) => a + b + c + d.length))
  println(ByArity.m((a, b) => c => a + b + c))
