class Foo:
  type False = false

object Probe:
  type False = false
  def a: Boolean = valueOf[False]
  def b: Unit = valueOf[False]
  def c = valueOf[3]
  def d: Int = valueOf[3]
  def e: Unit = valueOf[Foo#False]
  def f: Boolean = valueOf[Foo#False]
