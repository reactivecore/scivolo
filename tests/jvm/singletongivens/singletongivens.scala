class Q(val name: String)
transparent inline def q(using x: Q): x.type = x

class P[T <: Q & Singleton](using val qq: T):
  def r = qq.name

def show(using Q): String = new P[q.type]().r

def inner(a: Q)(using b: Q): String =
  given a.type = a
  new P[b.type]().r + " " + new P[a.type]().r

@main def singletongivens =
  given Q = Q("outer")
  println(show)
  println(inner(Q("a")))
