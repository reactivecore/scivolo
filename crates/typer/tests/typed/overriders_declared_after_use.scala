abstract class NameKind {
  type ThisInfo <: Info
  class Info { this: ThisInfo =>
    def kind: NameKind = NameKind.this
  }
}

object SignedName extends NameKind {
  class SignedInfo(sig: String) extends Info
  type ThisInfo = SignedInfo
}

trait Maker {
  type T
  def mk: T
  def id(t: T): T = t
}

object Meters extends Maker {
  def twice: Int = id(mk) * 2
  def mk: T = 4
  opaque type T = Int
}
