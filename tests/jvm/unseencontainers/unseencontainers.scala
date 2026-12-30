enum Is[T] { case AnInt extends Is[Int] }
trait Rec { type T }

/** The type of a given that only an ineligible container needs is inferred from the method being typed. */
object Signature {
  val first = M.h(Is.AnInt, Sh[Int]())
  object M {
    def h[X](w: Is[X], s: Sh[X]) = w match { case Is.AnInt => s.foo }
    val rec = { h(Is.AnInt, Sh[Int]()); new Rec { type T = Int } }
  }
  class Sh[A]
  object Sh { given ints: (e: Ev[Int]) => Ints = Ints(); given all: All = All() }
  class Ints { extension (s: Sh[Int]) def foo: String = "ints" }
  class All { extension [A](s: Sh[A]) def foo: String = "all" }
  class Ev[A]
  object Ev { given ev: Ev[M.rec.T] = Ev() }
}

/** The body of a transparent given that only an ineligible container needs calls the method being typed. */
object Body {
  val first = M.h(Is.AnInt, Sh[Int]())
  object M { def h[X](w: Is[X], s: Sh[X]) = w match { case Is.AnInt => s.foo } }
  class Sh[A]
  object Sh { given ints: (e: Ev) => Ints = Ints(e.n); given all: All = All() }
  class Ints(n: Int) { extension (s: Sh[Int]) def foo: String = "ints" + n }
  class All { extension [A](s: Sh[A]) def foo: String = "all" }
  class Ev(val n: Int)
  object Ev { transparent inline given ev: Ev = Ev(M.h(Is.AnInt, Sh[Int]()).length) }
}

/** Extension containers that take a receiver only by what a case knows are not tried. */
object unseencontainers {
  def main(args: Array[String]): Unit = {
    println(Signature.first + summon[Signature.Ev[Int]].getClass.getSimpleName)
    println(Body.first + summon[Body.Ev].n)
  }
}
