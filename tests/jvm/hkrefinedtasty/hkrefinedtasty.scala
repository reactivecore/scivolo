import lib.{L, T}

object tl extends T { type F[x] = List[x] }

object hkrefinedtasty {
  def main(args: Array[String]): Unit = {
    println(L.g(tl)(List(3)))
    println(L.g(new T { type F[x] = List[x] })(List(4)))
    println(L.len(tl)(List(1, 2)))
  }
}
