class Foo { def hi = "foo" }
class Bar extends Foo { override def hi = "bar" }
class C[T <: Foo](val t: T)
def mk: C[?] = C(Foo())
def mkBar: C[? <: Bar] = C(Bar())
class D[T <: Bar](val t: T)
def mkLoose: D[? <: Foo] = D(Bar())
def kind(x: Foo): String = "Foo"
def kind(x: Bar): String = "Bar"

@main def Test =
  val r = { val x = mk; x.t }
  println(r.hi)
  val s = { val x = mkBar; x.t }
  val b: Bar = s
  println(b.hi)
  val l = { val x = mkLoose; x.t }
  println(kind(l))
