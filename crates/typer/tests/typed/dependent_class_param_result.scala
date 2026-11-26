object DependentClassParamResult {
  class Inv[A](val a: A)
  def u(x: Inv[?] | Inv[Int]) = x.a
  def w(x: Inv[?]) = x.a
  val r = u(Inv(1))
  val s = w(Inv("s"))
}
