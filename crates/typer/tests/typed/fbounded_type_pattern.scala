trait Ord[T <: Ord[T]]:
  def self: T
  def name: String

class I3 extends Ord[I3]:
  def self: I3 = this
  def name: String = "I3"

object FBound:
  def n(a: Any): String = a match
    case x: Ord[t] => x.self.name
    case _ => "none"
