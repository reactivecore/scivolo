class Foo { def hi = "foo" }
class Bar extends Foo { override def hi = "bar" }
class C[T <: Foo](val t: T)
def mk: C[?] = C(Foo())
def mkBar: C[? <: Bar] = C(Bar())

@main def Test =
  val r = { val x = mk; x.t }
  println(r.hi)
  val s = { val x = mkBar; x.t }
  val b: Bar = s
  println(b.hi)
