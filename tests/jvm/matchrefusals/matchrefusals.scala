trait P
class Q extends P
trait Has { type A <: Int }

object Compared:
  def list(x: List[1 | "a"], y: List[Int]) = x == y
  def and(x: (P { def y: Int }) & Matchable, q: Q) = x == q
  def opt(x: Option[1 | 2 | "b"]) = x match
    case Some(1) => 1
    case Some("b") => 2
    case _ => 3
  def gen[T <: 1 | "a"](x: T) = x match
    case 1 => "one"
    case "a" => "a"
  def member(h: Has)(x: h.A | String) = x == 1
  def nul(x: 1 | "a" | Null) = x == null
  def many(x: 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | "a") = x == 5
  def run(): Unit =
    val x: 1 | "a" = 1
    println(x == 1)
    println(1 == x)
    println(x == 7)
    println(list(List(1), List(1)))
    println(opt(Some("b")))
    println(gen[1 | "a"]("a"))
    println(nul(null))
    println(many(5))
    println(x match { case 1 => "one"; case "a" => "a" })

sealed trait T1
case class CB(x: Int) extends T1
trait M
class N
final class Fin

object Refined:
  def refined(x: (T1 { def y: Int }) | Null) = x match
    case CB(_) => 1
    case null => 2
    case _ => 3
  def sealedAnd(x: (T1 & M) | Null) = x match
    case _: CB => 1
    case _ => 3
  def classAnd(x: (N & M) | Null) = x match
    case _: CB => 1
    case _ => 3
  def isFinal(x: (N { def y: Int }) | Null) = x.isInstanceOf[Fin]
  def run(): Unit =
    println(refined(new T1 { def y = 1 }))
    println(refined(null))
    println(sealedAnd(null))
    println(classAnd(null))
    println(isFinal(null))

object L:
  inline def union(x: Any): Int = x match
    case _: (Seq[?] | Array[Int]) => 5
    case _ => 6
  inline def withInt(x: Any): Int = x match
    case _: (Seq[?] | Int | Array[Int]) => 5
    case _ => 6
  inline def inter(x: Any): Int = x match
    case _: (Comparable[?] & Array[Int]) => 5
    case _: (Comparable[?] & Number) => 7
    case _ => 6
  inline def isArr(x: Any): Boolean = x.isInstanceOf[Array[Int]]
  inline def gen[T](x: Any): Boolean = x.isInstanceOf[Array[T]]

object Primitives:
  var n = 0
  def next(): Int = { n += 1; n }
  def letter(): Char = 'c'
  def unit(): Unit = n += 1
  def run(): Unit =
    println(L.union(next()))
    println(L.withInt(next()))
    println(L.inter(next()))
    println(L.isArr(next()))
    println(L.withInt(letter()))
    println(L.union(2.0))
    println(L.gen[String](next()))
    println(L.isArr(unit()))
    println(().isInstanceOf[Array[Int]])
    println(n)

object Test:
  def main(args: Array[String]): Unit =
    Compared.run()
    Refined.run()
    Primitives.run()
