trait Coll[+A] { type Repr <: Coll[A] }
trait Sorted[A] extends Coll[A] { type Repr <: Sorted[A]; def key: String = "sorted" }
class S extends Sorted[Int] { type Repr = S; override def key = "S" }
class T extends Sorted[Int] { type Repr = T }

type Bounded = Coll[Int] { type Repr <: Sorted[Int] }
type Aliased = Coll[Int] { type Repr = S }
type Nested = (Coll[Int] { type Repr <: Sorted[Int] }) { type Repr <: S }
type Rec = Coll[Int] { type E <: Sorted[Int]; type Repr <: E }

object Over:
  def g(x: S): String = "S"
  def g(x: Sorted[Int]): String = "sorted"
  def g(x: Coll[Int]): String = "coll"

def bounded(c: Bounded)(r: c.Repr) = List(r, new T)
def aliased(c: Aliased)(r: c.Repr) = List(r, new S)
def nested(c: Nested)(r: c.Repr) = List(r, new S)
def rec(c: Rec)(r: c.Repr) = List(r, new T)
def keyed(c: Bounded)(r: c.Repr) = List(r, new T).head.key

class Holder[C <: Bounded](val c: C):
  def join(r: c.Repr) = List(r, new T)

@main def refinedjoin(): Unit =
  val s = new S
  val c1: Bounded = new Coll[Int] { type Repr = S }
  println(Over.g(bounded(c1)(s.asInstanceOf[c1.Repr]).head))
  val c2: Aliased = new Coll[Int] { type Repr = S }
  println(Over.g(aliased(c2)(s).head))
  val c3: Nested = new Coll[Int] { type Repr = S }
  println(Over.g(nested(c3)(s.asInstanceOf[c3.Repr]).head))
  val c5: Rec = new Coll[Int] { type E = S; type Repr = S }
  println(Over.g(rec(c5)(s.asInstanceOf[c5.Repr]).head))
  println(keyed(c1)(s.asInstanceOf[c1.Repr]))
  val h = Holder(c1)
  println(Over.g(h.join(s.asInstanceOf[h.c.Repr]).head))
