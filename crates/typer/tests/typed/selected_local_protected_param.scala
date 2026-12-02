class A(val tag: String, protected[this] val pl: String) {
  def viaPl(o: A): String = o.pl
}
object Test {
  def main(args: Array[String]): Unit = println(new A("a", "la").viaPl(new A("b", "lb")))
}
