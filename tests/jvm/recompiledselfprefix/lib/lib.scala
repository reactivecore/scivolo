package q
trait Fac:
  def make: Int = 1
object Fac:
  class Delegate extends Fac
class Base extends Fac.Delegate
