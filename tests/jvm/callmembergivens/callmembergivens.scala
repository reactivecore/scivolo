/** The implicit scope of a type member of a call whose type argument is open (#1579). */
trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
object N extends Lo { given named: N[Named] = mk("Named of N") }

class Cmp; object Cmp { given cmp: N[Cmp] = mk("Cmp") }
class Named; object Named { given own: N[Named] = mk("Named") }
object O { opaque type Id = Int; def id(i: Int): Id = i; object Id { given N[Id] = mk("Id") } }

class S[X] { type St; def get: St = null.asInstanceOf[St] }
type W[X, T] = S[X] { type St = T }
def of[X, T](x: X, t: T): W[X, T] = new S[X] { type St = T; override def get: T = t }
class In[T](val t: T); class Co[+T](val t: T)
def in[X](s: S[X]): In[s.St] = new In(s.get)
def co[X](s: S[X]): Co[s.St] = new Co(s.get)

def name[T](i: In[T])(using n: N[T]): String = n.n
def nameCo[T](i: Co[T])(using n: N[T]): String = n.n
extension [T](i: Co[T])(using n: N[T]) def named: String = n.n
def same[T](i: In[T], t: T): String = s"${i.t} $t"

@main def callmembergivens(): Unit =
  println(name(in(of(0, Cmp()))))
  println(name(in(of(0, O.id(1)))))
  println(name(in(of(0, Named()))))
  println(nameCo(co(of(0, Cmp()))))
  println(co(of(0, Cmp())).named)
  println(co(of(0, 1)).named)
  val s = of(0, Cmp())
  println(name(in(s)))
  println(name(in(of[Int, Cmp](0, Cmp()))))
  println(same(in(of(0, "a")), "b"))
