trait C {
  def name: String = "C"
}

class Outer {
  val tag = "outer"
  object O extends C { self =>
    override def name: String = "O"
    def me: O.type = self
    def both: String = self.name + " " + tag
  }
  def f(): Unit = {
    object L extends C { local =>
      def me = local
    }
    println(L.me.name)
  }
}

object Test {
  def main(args: Array[String]): Unit = {
    val o = new Outer
    println(o.O.me.both)
    o.f()
  }
}
