//> using options -experimental
import scala.language.experimental.saferExceptions
class Bad extends Exception
class Bad2 extends Exception
/** Calls of methods with a `throws` result whose type parameter is inferred from their use. */
object throwsresults:
  def g[A](a: A): A throws Bad = a
  def two[A](a: A): A throws Bad throws Bad2 = a
  def un[A](a: A): A throws Bad | Bad2 = a
  def ls[A](a: A): List[A] throws Bad = List(a)
  def fixed(a: Int): Int throws Bad = a
  def id[A](a: A): List[A] = List(a)
  def pair[A, B](a: A, b: B): (A, B) = (a, b)
  def main(args: Array[String]): Unit =
    import unsafeExceptions.canThrowAny
    val y1: String = id(g("s")).head
    val y2 = id(two(2)); val z2: Int = y2.head
    val y3 = id(un("u")); val z3: String = y3.head
    val y4 = id(ls("l")); val z4: String = y4.head.head
    val y5 = id(fixed(5)); val z5: Int = y5.head
    val y6 = pair(g(1), g("6")); val z6: (Int, String) = y6
    val y7 = id(id(g(7))); val z7: Int = y7.head.head
    val y8 = List(g(8), g(9)); val z8: List[Int] = y8
    val y9 = Some(g(1)).map(_ + 1); val z9: Option[Int] = y9
    val y10 = id(id(g("a")).map(_.length)); val z10: List[List[Int]] = y10
    val y11 = (g(1), g("x")); val z11: (Int, String) = y11
    val y12 = if args.length == 0 then g(1) else g(2); val z12: Int = y12
    println((y1, z2, z3, z4, z5, z6, z7, z8, z9, z10, z11, z12))
