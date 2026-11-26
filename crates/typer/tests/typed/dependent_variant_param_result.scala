object DependentVariantParamResult {
  class Co[+A](val a: A)
  class Contra[-A](val f: A => String)
  def co(x: Co[?]) = x.a
  def contra(x: Contra[?]) = x.f
  def bounded(x: Co[? <: Number]) = x.a
  val c = co(Co("c"))
  val k = contra(Contra((s: String) => s))
  val b = bounded(Co(Integer.valueOf(1)))
}
