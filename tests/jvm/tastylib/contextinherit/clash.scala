//> using options -experimental
trait Doubled:
  def b(x: Int, y: Int): Int = x * y

class Clashing extends Plain:
  def a(x: Int): Int = x

class Mixed extends Plain, Doubled
