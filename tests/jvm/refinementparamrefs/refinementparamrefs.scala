trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
object N { given c: [A] => N[A] = mk("comp") }

trait Q { type T }
trait P { def f[A](x: A): Any }

class Members {
  val z = mk[{ def f(x: Int): x.type }]("k")
  given q: N[{ def f(x: Int): x.type }] = z
}
def result: N[{ def f(x: String, y: x.type): y.type }] = mk("result")
def param(x: N[{ def f(x: Int): x.type }]) = x.n

@main def refinementparamrefs(): Unit =
  val shown =
    given x: N[{ def f(x: Int): Int }] = mk("in")
    summon[N[{ def f(x: Int): x.type }]].n + summon[N[{ def f(x: Int): Int }]].n
  println(shown)
  println(Members().q.n + result.n + param(mk("a")))
  val same =
    given N[{ def f(x: Int): x.type }] = mk("x.type")
    summon[N[{ def f(y: Int): y.type }]].n
  println(same)
  val curried =
    given N[{ def f(x: String)(y: x.type): y.type }] = mk("curried")
    summon[N[{ def f(a: String)(b: a.type): b.type }]].n
  println(curried)
  val selected =
    given N[{ def f(q: Q): q.T }] = mk("q.T")
    summon[N[{ def f(r: Q): r.T }]].n
  println(selected)
  val polymorphic =
    given N[P { def f[A](x: A): x.type }] = mk("poly")
    summon[N[P { def f[B](y: B): y.type }]].n
  println(polymorphic)
  val sibling =
    given N[{ val a: Q; def f(b: a.type): a.T }] = mk("a.type")
    summon[N[{ val a: Q; def f(b: a.type): a.T }]].n
  println(sibling)
  val elements =
    given N[{ def f(q: Q)(x: Array[q.type]): Int }] = mk("Array[q.type]")
    summon[N[{ def f(r: Q)(y: Array[r.type]): Int }]].n
  println(elements)
  val contextual =
    given N[{ def f(x: Int)(using y: x.type): Int }] = mk("using x.type")
    summon[N[{ def f(a: Int)(using b: a.type): Int }]].n
  println(contextual)
  val other =
    given N[{ def f(x: Int, z: Int)(y: x.type): Int }] = mk("x")
    summon[N[{ def f(a: Int, c: String)(b: a.type): Int }]].n
  println(other)
