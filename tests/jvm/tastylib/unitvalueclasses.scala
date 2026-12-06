package scala.probe

class UnitValue(val u: Unit) extends AnyVal

class UnitUses {
  def made(): Int = UnitValue(()).hashCode
  def bounded[T <: Unit](t: T): T = t
  def unit(): Unit = bounded(())
}
