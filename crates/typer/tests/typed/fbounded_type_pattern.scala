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

class Box[X]
class Q[A <: Box[B], B]:
  def a: A = ???
class F[A <: (B => Int), B]:
  def a: A = ???
class W[A <: (A => Int)]:
  def a: A = ???
class N[A <: Ord[B], B <: Ord[B]]:
  def a: A = ???
class K[A >: B, B]:
  def a: A = ???

object Overloads:
  def f(x: Ord[?]): String = "ord"
  def f(x: Any): String = "any"
  def g(x: Box[?]): String = "box"
  def g(x: Any): String = "any"
  def h(x: Nothing => Int): String = "fun"
  def h(x: Any): String = "any"
  def o(x: Any): String = x match
    case x: Ord[t] => f(x.self.self)
    case v: Q[a, b] => g(v.a)
    case v: F[a, b] => h(v.a)
    case v: W[a] => "w"
    case v: N[a, b] => "n"
    case v: K[a, b] => "k"
    case _ => "none"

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
