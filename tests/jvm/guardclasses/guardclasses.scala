object guardclasses {
  def anon(a: Int): Any =
    List(a, 2).collect { case x if { val s = new Object { override def toString = "q" }; s.toString == "q" } => x }

  def local(xs: List[Int]): List[Int] =
    xs.collect {
      case x if { class Twice { def get: Int = x * 2 }; new Twice().get > 2 } => x
    }

  def generic(xs: List[String]): List[String] =
    xs.collect { case s if { def first[T](l: List[T]): T = l.head; first(List(s)).nonEmpty } => s }

  def caseClass(xs: List[Int]): List[Int] =
    xs.collect { case x if { case class P(v: Int); P(x) == P(3) } => x }

  def nested(xs: List[Int]): List[Int] =
    xs.collect { case x if { trait T { def v: Int = x }; object O extends T; O.v % 2 == 1 } => x }

  def main(args: Array[String]): Unit = {
    println(anon(1))
    println(local(List(1, 2, 3)))
    println(generic(List("a", "")))
    println(caseClass(List(1, 3)))
    println(nested(List(1, 2, 3)))
  }
}
