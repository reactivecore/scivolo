// Calls of one method whose arguments are blocks or nested calls, retried with a view on the
// qualifier after the call fails: the arguments are typed once and kept.
import scala.language.implicitConversions

def side(n: Int): Int =
  println(s"side $n")
  n

class M(val n: Int):
  def add(o: M): M = M(n + o.n)
  def both(o: M, p: M): M = M(n + o.n + p.n)
  def lazily(o: => M): M = M(n + o.n)

class W(val n: BigInt):
  def add(o: W): W = W(n + o.n)
  def both(o: W, p: W): W = W(n + o.n + p.n)
  def lazily(o: => W): W = W(n + o.n)
  override def toString = s"W($n)"

object M:
  implicit def toW(m: M): W = W(BigInt(m.n))

@main def singleargviews(): Unit =
  val w = W(BigInt(7))
  println(M(1).add(M(2).add(w)))
  println(M(1).add({ val x = side(5); W(BigInt(x)) }))
  println(M(1).add({ val v = side(1); M(v).add(w) }))
  println(M(1).add(if side(6) > 0 then M(2).add(w) else w))
  println(M(1).add(M(2).add(M(3).add(M(4).add(M(5).add(M(6).add(M(7).add(M(8).add(w)))))))))
  println(M(1).both(w, w))
  println(M(1).both({ val a = side(2); W(BigInt(a)) }, w))
  println(M(1).lazily({ side(3); w }))
  println(M(1).add({ val m = side(4); M(m) }).n)
