class PM(val scrutinee: Int):
  def run(xs: List[Int]): Option[List[Int]] =
    val seen = collection.mutable.Set[Int]()
    def isNew(x: Int) = seen.add(x)
    object Alts:
      def unapply(ys: List[Int]): Option[List[Int]] =
        val acc = List.newBuilder[Int]
        def rec(zs: List[Int]): Boolean = zs match
          case z :: rest if z != scrutinee && isNew(z) =>
            acc += z
            rec(rest)
          case Nil => true
          case _ => false
        if rec(ys) then Some(acc.result()) else None
    xs match
      case Alts(r) => Some(r)
      case _ => None

object Test:
  def main(args: Array[String]): Unit =
    println(PM(3).run(List(1, 2, 4)))
    println(PM(3).run(List(1, 3)))
    println(PM(3).run(List(1, 1)))
