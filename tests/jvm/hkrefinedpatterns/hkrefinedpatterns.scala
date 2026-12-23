trait T { type F[_] <: Iterable[?] }

object Test {
  object tl extends T { type F[x] = List[x] }

  def pm(t: T { type F[x] <: List[x] })(x: Any): Int = x match {
    case l: t.F[Int] @unchecked => l.length
    case _                      => -1
  }

  def param(t: T { type F[x] <: List[x] })(x: t.F[Int]): Int = x.length

  def cast(t: T { type F[x] <: List[x] })(x: Any): Int = x.asInstanceOf[t.F[Int]].length

  def main(args: Array[String]): Unit = {
    println(pm(tl)(List(1, 2)))
    println(pm(tl)("no list"))
    println(param(tl)(List(1, 2, 3)))
    println(cast(tl)(List(4)))
  }
}
