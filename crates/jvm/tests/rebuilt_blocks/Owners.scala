object Uses {
  def function(): String = Places.made
  def argument(): String = Places.twice(List(1).map(i => Places.here).head)
  def nested(): String = Places.twice { val f = (i: Int) => { val g = (j: Int) => Places.here; g(i) }; f(1) }
}

@main def run(): Unit = {
  println(Uses.function())
  println(Uses.argument())
  println(Uses.nested())
}
