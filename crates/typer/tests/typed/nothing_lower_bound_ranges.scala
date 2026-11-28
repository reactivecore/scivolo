type N = Nothing
class Box[X](val x: X):
  def name: String = "box"
trait C1[A <: B => Int, B >: N]:
  def a: A
trait C2[A <: B => Int, B >: Nothing]:
  def a: A
trait C3[A <: B => Int, B]:
  def a: A
trait C4[A <: Box[B => Int], B >: N]:
  def a: A

def f(x: Any): Int = x match
  case x: C1[a, b] => 1
  case x: C2[a, b] => 2
  case x: C3[a, b] => 3
  case x: C4[a, b] => x.a.name.length
  case _ => 0
