package q

import p.po.*

object Holder:
  val anon = new p.Base with p.Mixin {}
  lazy val local =
    class InVal extends p.Outer.Nested
    InVal()
  def po: PoAlias = fromPackageObject
  def usesTop: Int = top.ext

class Same extends Sibling
class Sibling

case class Data(i: Int)

object CopyUse:
  def c(d: Data): Data = d.copy(i = 2)
