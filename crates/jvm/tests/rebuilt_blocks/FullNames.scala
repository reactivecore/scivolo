class Places {
  val field: String = Names.of { val a = 1; def f(x: Int) = { val inner = x; inner }; f(a) }
  def method: String = Names.of { class Local { val m = 2; def n(k: Int) = k }; Local().n(1) }
  def nested: String = { def deep = Names.of((i: Int) => { lazy val z = i; z }); deep }
}

@main def run(): Unit = {
  println(Places().field)
  println(Places().method)
  println(Places().nested)
}
