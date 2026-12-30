@main def aliasedviews(): Unit = {
  import Syntax.toOps
  val v: data.ValidatedChain[String, Int] = new Validated(1)
  println(v.toEither.leftMap(_ => "x"))
  println(List(v).map(_.toEither.leftMap(_ => 2)))
}
