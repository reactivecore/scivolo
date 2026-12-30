/** `summon` of a context function type. */
trait Ev; given Ev()
class Ev2; given Ev2()
trait W { def w: String }
def named(s: String): W = new W { def w = s }
class A(val n: Int); given A = A(3)

@main def summonedcontextfunctions(): Unit =
  locally {
    given cf: (Ev ?=> W) = named("cf")
    println(summon[Ev ?=> W].w)
    val s = summon[Ev ?=> W]
    println(s.w)
  }
  locally {
    given two: (Ev ?=> Ev2 ?=> W) = named("two")
    println(summon[Ev ?=> Ev2 ?=> W].w)
  }
  locally {
    given both: ((Ev, Ev2) ?=> W) = named("both")
    println(summon[(Ev, Ev2) ?=> W].w)
  }
  locally {
    given plain: W = named("plain")
    println(summon[Ev ?=> W].w)
  }
  locally {
    given n: (A ?=> Int) = summon[A].n
    println(summon[A ?=> Int])
    given inner: A = A(7)
    println(summon[A ?=> Int])
  }
