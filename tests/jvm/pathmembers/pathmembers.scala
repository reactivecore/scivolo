/** Results that name a type member on a longer path of the argument, as `a.in.T`. */
import scala.compiletime.testing.typeChecks

trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
object N extends Lo {
  given int: N[Int] = mk("Int")
  given str: N[String] = mk("String")
  given bool: N[Boolean] = mk("Boolean")
}

trait A { type T; val in: A }
class Ep[I, O]
class In[T]
def ep(a: A): Ep[a.in.T, a.T] = Ep()
def in(a: A): In[a.in.T] = In()
def deep[X](a: A, x: X): In[(a.in.in.in.T, X)] = In()
def fun(a: A): a.in.T => Int = _ => 1

def send[I, O](e: Ep[I, O], i: I)(using n: N[I], m: N[O]): String = n.n + m.n + i
def pair[X, Y](i: In[(X, Y)])(using n: N[X], m: N[Y]): String = n.n + m.n
def arg[X, Y](f: X => Y)(using n: N[X]): String = n.n

object c extends A { type T = String; val in: A { type T = Int } = new A { type T = Int; val in = c } }
class K extends A { type T = Boolean; val in: c.type = c }
class L extends A {
  type T = Boolean
  val in: A { type T = List[Int]; val in: c.type } = new A { type T = List[Int]; val in: c.type = c }
}

@main def pathmembers(): Unit = {
  println(send(ep(c), 7))
  println(typeChecks("send(ep(c), \"s\")"))
  val d = c
  println(send(identity(ep(d)), 7))
  val k = new K
  println(send(ep(k), "s"))
  val l = new L
  println(pair(deep(l, true)))
  println(arg(fun(c)))
  println(List(1, 2).map(fun(c)))
  println(arg(fun(k)))
}
