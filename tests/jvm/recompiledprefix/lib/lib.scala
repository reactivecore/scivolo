package p

trait Fac:
  def make: Int = 1

object Fac:
  class Delegate extends Fac

object Obj extends Fac.Delegate
