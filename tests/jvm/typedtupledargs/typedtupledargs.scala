object Over:
  def beside(f: ((Int, String)) => Int): String = s"tuple ${f((3, "ab"))}"
  def beside(f: String): String = "string"
  def bound[T <: (Int, String)](x: T, f: T => Int): String = s"bound ${f(x)}"
  def bound(x: Int, f: String): String = "string"
  def context(f: ((Int, String)) ?=> Int): String = s"context ${f(using (4, "abc"))}"
  def context(f: String): String = "string"

@main def typedtupledargs =
  println(Over.beside((a: Int, b: String) => a + b.length))
  println(Over.bound((5, "a"), (a: Int, b: String) => a + b.length))
  println(Over.context((a: Int, b: String) ?=> a + b.length))
