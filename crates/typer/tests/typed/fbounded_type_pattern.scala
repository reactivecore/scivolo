trait Ord[T <: Ord[T]]:
  def self: T
  def name: String

class I3 extends Ord[I3]:
  def self: I3 = this
  def name: String = "I3"

class P[A <: B, B]:
  def a: A = ???

class C[A <: List[B], B]:
  def a: A = ???

object FBound:
  def n(a: Any): String = a match
    case x: Ord[t] => x.self.name
    case _ => "none"
  def e(x: Any): String = x match
    case v: java.lang.Enum[t] => v.name
    case _ => "none"
  def p(x: Any): Any = x match
    case v: P[a, b] => v.a
    case v: C[a, b] => v.a.headOption
    case _ => 0
