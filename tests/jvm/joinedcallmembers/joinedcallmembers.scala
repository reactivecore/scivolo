/** Two calls with type members of different types as invariant arguments, which dotty refuses (upstream bug 204, #1579). */
class S[X] { type St; def get: St = null.asInstanceOf[St] }
type W[X, T] = S[X] { type St = T }
def of[X, T](x: X, t: T): W[X, T] = new S[X] { type St = T; override def get: T = t }
class In[T](val v: T)
def in[X](s: S[X]): In[s.St] = new In(s.get)

class An { def name: String = "An" }
class Cat extends An { override def name = "Cat" }
class Dog extends An { override def name = "Dog" }
def both[A](a: In[A], b: In[A]): List[In[A]] = List(a, b)

@main def joinedcallmembers(): Unit =
  val found = both(in(of(0, Dog())), in(of(0, Cat())))
  println(found(0).v.name)
  println(found(1).v.name)
