object O {
  def f(s: String): Int ?=> String = "cf" + s + summon[Int]
  def f(s: Any): String = "any" + s
}

class Base {
  def g(s: String): Int ?=> String = "base" + s + summon[Int]
  def g(n: Int): String = "int" + n
}

class Derived extends Base {
  override def g(s: String): Int ?=> String = "derived" + s + summon[Int]
  def g(b: Boolean): Int ?=> String = "bool" + b + summon[Int]
}

@main def ctxresultoverloads(): Unit = {
  given Int = 5
  println(O.f("a"))
  println(O.f(1))
  val b: Base = new Derived
  println(b.g("x"))
  println(b.g(2))
  println(new Derived().g(true))
}
