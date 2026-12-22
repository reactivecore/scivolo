class R { def apply(t: (Int, Int)): String = "apply " + t }
class S {
  def op: R = new R
  def op(x: String): String = "method " + x
}
class T {
  def op: R = new R
  def op(x: Any): String = "method " + x
}

@main def overloadtupledapply(): Unit = {
  println(new S op (1, 2))
  println(new T op (3, 4))
  println(new S().op(5, 6))
  println(new S op "a")
}
