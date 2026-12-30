trait N[T] { def n: String }
trait Low { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Low {
  given int: N[Int] = new N[Int] { def n = "Int" }
  given ints: N[List[Int]] = new N[List[Int]] { def n = "List[Int]" }
}

class S { type St }
type W[T] = S { type St = T }
class In[T]

def aliased[T](t: T): W[T] = new S { type St = T }
def refined[T](t: T): S { type St = T } = new S { type St = T }
def member(s: S): In[s.St] = In()
def name[T](i: In[T])(using n: N[T]): String = n.n

@main def blockarguments(): Unit =
  println(name(member({ val z = List(1); refined(z) })))
  println(name(member({ val z = 1; refined(z) })))
  println(name(member({ val z = 1; aliased(z) })))
  println(name(member({ val z = "a"; refined(z) })))
  println(name(member({ val z = 1; { val y = z; refined(y) } })))
  println(name(member(if true then { val z = 1; aliased(z) } else { val y = 2; aliased(y) })))
