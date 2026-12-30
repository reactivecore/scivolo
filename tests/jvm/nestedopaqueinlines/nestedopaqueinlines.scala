object T:
  opaque type V = Int
  def V(i: Int): V = i
  class Q(val v: V)

  object Major:
    def own: V = 3
    inline def z: V = own
    inline def y: V = z
    inline def x: V = add(y, z)
    def add(a: V, b: V): V = a + b
    inline def made: Q = new Q(z)
    transparent inline def created = new Q(y)
    object Deep:
      inline def d: V = add(own, x)
      inline def e: V = d

  object Minor:
    def r: V = Major.x
    inline def t: V = Major.Deep.e
    def u: V = t
    val q = Major.created

  object Ops:
    inline def add(a: V, inline b: Int): V = a + b
    inline def inc(v: V): V = add(v, 1)
    inline def twice(v: V): V = inc(inc(v))
    inline def count(inline n: Int): V = inline if n == 0 then 0 else inc(count(n - 1))
    extension (v: V)
      inline def up: V = twice(v)
      inline def show: String = "v" + v

object Lists:
  opaque type L[A] = List[A]
  object I:
    inline def one[A](a: A): L[A] = List(a)
    inline def cat[A](x: L[A], y: L[A]): L[A] = x ++ y
    inline def two[A](a: A): L[A] = cat(one(a), one(a))

@main def nestedopaqueinlines(): Unit =
  println(T.Major.y)
  println(T.Major.x)
  println(T.Major.made.v)
  println(T.Major.created.v)
  println(T.Major.Deep.e)
  println(s"${T.Minor.r} ${T.Minor.t} ${T.Minor.u} ${T.Minor.q.v}")
  import T.Ops.*
  println(T.V(1).up.show)
  println(count(3))
  println(Lists.I.two("a"))
