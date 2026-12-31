trait A
type B = A { type Q = String }

/** Type members only a refinement declares, imported from a value: by a wildcard, a selector, a
  * renaming one, and from a class parameter of an alias. */
object Named {
  val p: A { type Q = String; type R[X] = List[X] } = new A { type Q = String; type R[X] = List[X] }
}

object Selected {
  import Named.p.{Q as Z, R}
  def f(r: R[Int]): Z = "sum " + r.sum
}

class Aliased(val p: B) {
  import p.*
  def g(q: Q): Q = q + "!"
}

def bounded(p: A { type Q <: CharSequence }, q: p.Q): Int = {
  import p.*
  val y: Q = q
  y.length
}

@main def refinementimports(): Unit = {
  val p: A { type Q = String } = new A { type Q = String }
  import p.*
  val x: Q = "q"
  println(x)
  println(Selected.f(List(1, 2)))
  println(new Aliased(new A { type Q = String }).g("x"))
  println(bounded(p, "abc"))
}
