import scala.scalanative.unsafe.*

object A {
  @exported("scivolo_dup") def one(x: CInt): CInt = x + 1
}

object B {
  @exported("scivolo_dup") def two(x: CInt): CInt = x + 2
}

object dup {
  def main(args: Array[String]): Unit = {
    println(A.one(1))
    println(B.two(1))
  }
}
