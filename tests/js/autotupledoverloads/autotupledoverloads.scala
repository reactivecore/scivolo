trait Route[S] {
  final def url(state: S): String = s"url$state"
  final def url(using ev: Unit =:= S): String = url(ev(()))
}

object checkout extends Route[(String, Boolean)]

object AutoTupledOverloads {
  def main(args: Array[String]): Unit = println(checkout.url("pro", true))
}
