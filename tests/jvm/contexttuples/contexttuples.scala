/** Context functions as arguments whose expected type is a type variable below another one: elements of
  * tuples, and arguments of nested generic calls. */
object contexttuples {
  type C = Int ?=> Int
  def f(m: Map[String, C]): Int = m("a")(using 5)
  def p(m: (String, C)): Int = m._2(using 6)
  def l(m: List[C]): Int = m.head(using 7)
  def t3(m: (String, C, C)): Int = m._3(using 8)
  def o(m: Option[(Int, C)]): Int = m.get._2(using 9)
  def mk[V](e: Option[V]): List[V] = e.toList
  def same[V](e: List[V]): List[V] = e
  def bounded[A <: AnyRef](a: A): Option[A] = Some(a)
  def both[A <: AnyRef, B <: AnyRef](a: A, b: B): (A, B) = (a, b)
  def main(args: Array[String]): Unit = {
    println(f(Map("a" -> summon[Int])))
    println(f(Map(("a", summon[Int]))))
    println(p("a" -> summon[Int]))
    println(p(("a", summon[Int])))
    println(l(List(summon[Int])))
    println(t3(("a", summon[Int], summon[Int] + 1)))
    println(o(Some((1, summon[Int]))))
    println(o(Some(1 -> summon[Int])))
    val m: Map[String, C] = Map("a" -> summon[Int], "b" -> (summon[Int] + 1))
    println(m("b")(using 1))
    val some: List[C] = mk(Some(summon[Int]))
    println(some.head(using 10))
    val list: List[C] = same(List(summon[Int], summon[Int] * 2))
    println(list(1)(using 11))
    val below: List[C] = mk(bounded(summon[Int]))
    println(below.head(using 12))
    val functions: List[Int => Int] = mk(bounded(x => x + 1))
    println(functions.head(13))
    val pair: (C, Int => Int) = both(summon[Int], x => x * 3)
    println(pair._1(using 14) + pair._2(1))
  }
}
