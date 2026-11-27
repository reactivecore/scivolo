trait A:
  type U <: Unit
  def mk: U
  def f(x: Int): Int = 1
  def f(x: Any): U = mk
  def a: U = f(1)

class P[V <: Unit](v: V):
  def g(x: Int): Int = 1
  def g(x: Any): V = v
  def b: V = g(1)
