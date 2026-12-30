package lib

trait Unit3 extends Any
class Meter(val i: Int) extends AnyVal with Unit3 { override def toString = "m" + i }
class Text(val s: String) extends AnyVal { override def toString = "s" + s }

object Opaques {
  opaque type T = Meter
  opaque type U <: Unit3 = Meter
  opaque type S <: Text = Text
  def t(i: Int): T = new Meter(i)
  def u(i: Int): U = new Meter(i)
  def s(x: String): S = new Text(x)
}
