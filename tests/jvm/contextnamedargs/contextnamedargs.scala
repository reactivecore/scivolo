object Test:
  type Contextual[T] = (Int, String) ?=> T

  class V(val n: Int):
    def select(k: Int, receiver: Int, resolve: Boolean = true): Contextual[Int] =
      n + k + receiver + summon[Int] + summon[String].length + (if resolve then 1 else 0)

  def cases(n: Int): V = new V(n)

  def run: Contextual[Int] = cases(1).select(2, receiver = 3)

  def main(args: Array[String]): Unit =
    given Int = 10
    given String = "ab"
    println(run)
    println(cases(4).select(receiver = 5, k = 6, resolve = false))
