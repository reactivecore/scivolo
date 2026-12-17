class H[F[G[_]]]
object KindNest {
  val h = new H[[X] =>> List]
  def main(args: Array[String]): Unit = println("ran")
}
