class C:
  type T
  def t(): T = null.asInstanceOf[T]

object Skolems:
  def mk(): C = new C
  def f(c: C): c.T = c.t()
  def g(c: C, d: C): (c.T, d.T) = (c.t(), d.t())
  def h(c: C): List[c.T] = List(c.t())
  def pair = (f(mk()), f(mk()))
  def both = g(mk(), mk())
  def lists = (h(mk()), h(mk()))
