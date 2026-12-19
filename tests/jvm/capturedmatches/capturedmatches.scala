/** Matches with a variable that a closure shares as their only result or as their scrutinee. */
object capturedmatches {
  case class P(n: Int)
  class V(val n: Int) extends AnyVal
  enum E { case A(n: Int); case B }
  def id[T](x: T): T = x
  def twice[T](v: => T): T = { v; v }

  def int(a: Int): Int = { var v = a; val g = () => v += 1; g(); a match { case _ => v } }
  def string(a: Int): Any = { var v = "s" + a; val g = () => v; a match { case _ => v } }
  def long(a: Int): Long = { var v = 5L; val g = () => v; a match { case 1 => v } }
  def generic(a: Int): Any = { var v = a; val g = () => v; id(a match { case 1 => v }) }
  def array(a: Int): Int = { var v = Array(a); val g = () => v; (a match { case _ => v })(0) }
  def value(a: Int): Int = { var v = new V(a); val g = () => v; (a match { case _ => v }).n }
  def union(a: Int): Any = { var v: Int | String = a; val g = () => v; a match { case _ => v } }
  def parameter[T <: P](t: T): Int = { var v = t; val g = () => v; (t match { case _ => v }).n }
  def scrutinee(a: Int): Int = { var v: Any = P(a); val g = () => v; v match { case P(n) => n; case _ => 0 } }
  def tuple(a: Int): Any = { var t: E = E.A(a); lazy val l = t; ((a -> t) match { case (x, y) => t }, l) }
  def nested(a: Int): Any = { var v = P(a); val g = () => v; a match { case _ => a match { case _ => v } } }
  def cases(a: Int): String = { var v = "x"; val g = () => v; a match { case 1 => v; case _ => v } }
  def inCatch(a: Int): Int = { var v = a; (try { v += 1; 1 / a } catch { case _: ArithmeticException => v match { case _ => v } }) + twice(v) }
  def inFinally(a: Int): Int = { var v = a; try v += 1 finally v += (a match { case _ => v }); twice(v) }
  def inLambda(a: Int): List[Any] = { var v = "l"; List(a).map { case _ => v } }

  def main(args: Array[String]): Unit = {
    println(int(1)); println(string(1)); println(long(1)); println(generic(1)); println(array(1)); println(value(1))
    println(union(1)); println(parameter(P(1))); println(scrutinee(1)); println(tuple(1)); println(nested(1)); println(cases(1))
    println(inCatch(0)); println(inFinally(1)); println(inLambda(1))
    println(try long(2) catch { case e: MatchError => e.getMessage })
  }
}
