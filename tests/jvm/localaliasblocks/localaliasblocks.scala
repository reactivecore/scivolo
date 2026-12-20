class Config[F[_]](val n: Int)
object Config { def apply[F[_]](n: Int): Config[F] = new Config[F](n) }

def make(p: Int): Config[?] = {
  type F[_] = Any
  Config.apply[F](p): @annotation.nowarn("msg=deprecated")
}

def inferred(p: Int) = {
  type G[X] = List[X]
  Config[G](p)
}

def element(p: Int) = {
  type Pair[X] = (X, X)
  val one: Pair[Int] = (p, p + 1)
  one
}

@main def Test(): Unit = {
  println(make(3).n)
  val c: Config[List] = inferred(4)
  println(c.n)
  println(element(5)._2)
}
