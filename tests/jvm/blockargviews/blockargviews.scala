// Overloaded calls whose arguments are blocks or matches, retried with a view on the qualifier
// after no alternative applies: the arguments are typed once and kept.
def side(n: Int): Int =
  println(s"side $n")
  n

@main def blockargviews(): Unit =
  val big = BigInt(3)
  println(1 + { val x = 5; x * big })
  println(2 * { def twice(b: BigInt) = b * 2; twice(big) })
  println(1 + { val x = side(4); 1 + { val y = side(x); y * big } })
  println(3 - (big match { case b if b > 2 => b; case _ => BigInt(0) }))
  println(1 + { val x = 2; x * 3 })
  println(1L * { class K(val v: BigInt); K(big).v })
