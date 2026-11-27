class R(val x: Int)

object R {
  implicit class R(val x: Int) { def twice = x * 2 }
}

object Test {
  val r = R.R(4)
  val y: Int = r.twice
}
