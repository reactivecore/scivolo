trait Maker {
  type T
  def mk: T
  def id(t: T): T = t
}

object Meters extends Maker {
  opaque type T = Int
  def mk: T = 4
  def twice: Int = id(mk) * 2
}
