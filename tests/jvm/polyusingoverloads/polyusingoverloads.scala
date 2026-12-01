object M:
  def create[T](using n: Int)(m: String, a: Int): Int =
    create[T](m, a, List(m))

  def create[T](using n: Int)(m: String, a: Int, ps: List[String]): Int =
    m.length + a + ps.size + n

object polyusingoverloads:
  def main(args: Array[String]): Unit =
    given Int = 10
    println(M.create[String]("ab", 1))
    println(M.create[String]("ab", 1, Nil))
