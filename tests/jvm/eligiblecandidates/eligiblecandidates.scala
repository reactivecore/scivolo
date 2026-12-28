// Givens whose types decide whether a search tries them (#1471).

trait N[T] { def n: String }
class In[T]
def mk[T](s: String): N[T] = new N[T] { def n = s }

trait UpperLow { given low: [T] => N[T] = mk("low") }
object Upper extends UpperLow { given in: [A] => N[In[? <: A]] = mk("in") }

trait BoundedLow { given low: [T] => N[T] = mk("low") }
object Bounded extends BoundedLow { given in: [A <: AnyVal] => N[In[? <: A]] = mk("in") }

trait LowerLow { given low: [T] => N[T] = mk("low") }
object Lower extends LowerLow { given in: [A] => N[In[? >: A]] = mk("in") }

class St[A](val a: A)
class Mo[F[_]](val n: String)
given mSt: Mo[St] = Mo("mSt")
extension [F[_], A](fa: F[A]) def none(using m: Mo[F]): String = s"extension ${m.n}"
class Ops[F[_], A](fa: F[A]) { def none(using m: Mo[F]): String = s"conversion ${m.n}" }

class M(val s: String)
implicit def m(l: Long): M = new M("long")

/** An extension method beside a conversion defined further inside. */
def extensionFirst: String =
  given c: [F[_], A] => Conversion[F[A], Ops[F, A]] = Ops(_)
  St(1).none

/** A conversion that does not take the tree hides none of its name. */
def outerConversion: String =
  implicit def m(i: Int): M = new M("int")
  val l = 5L
  val r: M = l
  r.s

/** Extension methods of a container named by a path and of a given with type parameters. */
trait Ctx:
  object inner:
    type X
    extension (self: X) def foo: String = "path"
  def x: inner.X
def ofPath(c: Ctx): String = c.x.foo

trait Fun[G[_]]
trait Fun2[H[_]]
given Fun[List]()
given [J[_]] => (f: Fun[J]) => Fun2[J]:
  extension [A, B](j: J[(A, B)]) def both: String = "given"

/** A given whose own class declares the type searched, and a value for its singleton type. */
trait Rep[T] { type R; def n: String }
given [T] => Rep[List[T]]:
  type R = Option[T]
  def n = "class"
def rep[A, B](a: A, b: B)(using r: Rep[A] { type R = B }): String = r.n

object Single { given one: String = "one" }

@main def eligiblecandidates(): Unit =
  locally { import Upper.given; println(summon[N[In[? <: Int]]].n) }
  locally { import Bounded.given; println(summon[N[In[? <: Int]]].n) }
  locally { import Lower.given; println(summon[N[In[? >: Int]]].n) }
  println(extensionFirst)
  println(outerConversion)
  println(ofPath(new Ctx { def x = 1.asInstanceOf[inner.X] }))
  println(List((1, "a")).both)
  println(rep(List(1), Option(1)))
  locally { import Single.given; println(summon[Single.one.type]) }
