class A(val tag: String) {
  object O {
    def where(): String = "in O of " + tag
  }
}

object Main {
  def main(args: Array[String]): Unit = println(new A("a").O.where())
}
