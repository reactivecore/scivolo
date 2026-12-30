/** Type parameters bounded by one of an earlier clause, inferred after its union type (#1579). */
class TN(s: String) { override def toString = s }
type PS = Int | TN
extension [T](xs: List[T])
  def zd[V <: T](f: T => V): List[V] = xs.map(f)
  def zk[V <: T](f: T => V)(using DummyImplicit): List[V] = xs.map(f)
def zz[T, V <: T](xs: List[T], f: T => V): List[V] = xs.map(f)
def zy[T, V <: T](xs: List[T])(f: T => V): List[V] = xs.map(f)
def zx[T](xs: List[T])[V <: T](f: T => V): List[V] = xs.map(f)
class Bx[+T](val x: T) { def m[V >: T](f: T => V): V = f(x); }
extension [T](b: Bx[T]) { def em[V >: T](f: T => V): Bx[V] = Bx(f(b.x)); def ew[V <: T](v: V): Bx[V] = Bx(v) }
class An; class Dog extends An; class Cat extends An
def id[A <: PS](a: A): A = a
def a: List[PS] = List(1, TN("a"))
def s: List[Int | String] = List(1, "a")
def da: Bx[Dog | Cat] = Bx(Dog())
@main def laterclausebounds(): Unit =
  val y1 = a.zd(id)
  println(y1: List[PS])
  val y2 = zd(a)(id)
  println(y2: List[PS])
  val y3 = zy(a)(id)
  println(y3: List[PS])
  val y4 = zx(a)(id)
  println(y4: List[PS])
  val y5 = zz(a, id)
  println(y5: List[PS])
  val y6 = a.zd(x => x)
  println(y6: List[PS])
  val y7 = s.zd(identity)
  println(y7: List[Int | String])
  val y8 = a.zk(id)
  println(y8: List[PS])
  val y9 = List(1, "a").zd(x => x)
  println(y9)
  val b1 = da.em(x => x)
  println((b1: Bx[Dog | Cat]).x != null)
  val b2 = da.ew(Dog())
  println((b2: Bx[Dog]).x != null)
  val b3 = da.m(x => x)
  println(b3 != null)
