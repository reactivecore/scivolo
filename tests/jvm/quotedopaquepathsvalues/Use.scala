object Ids:
  opaque type Id = Int
  opaque type L[A] = List[A]
  given inner: Show[Int] = new Show[Int] { def show(a: Int) = "inner" + a }
  val x: Ids.Id = 4
  val l: Ids.L[Ids.Id] = List(1, 2)
  val a = List(T.inc(x), T.inc[Ids.Id](5), T.as(x), T.mk[Ids.Id])
  val b = List(T.show(x), T.show[Ids.Id](1), T.dec(Option(x)), T.dec(x))
  val three: Id = 3
  def m(i: Ids.Id) = { def in(j: Ids.Id) = T.inc(j) + T.inc(i); (1 to 2).map(k => in(k)) }
  inline def out(i: Ids.Id): Int = T.inc(i)
  inline def out2(i: Id): Int = T.inc(i)
object Other:
  val x: Ids.Id = Ids.x
  val a = List(T.inc(x), T.inc[Ids.Id](x), T.as(x), T.mk[Ids.Id])
  val b = List(T.show(x), T.dec(Option(x)))
  val d = List(T.tinc(x), T.tinc(Ids.l))
  val e = List(Ids.out(x), Ids.out2(x))
object Sib:
  opaque type S = Int
  val s: Sib.S = 1
  val a = List(T.inc(s), T.inc(Ids.x), T.as(Ids.x))
object Use:
  def main(args: Array[String]): Unit =
    println(Ids.a); println(Ids.b); println(Ids.m(Ids.three))
    println(Other.a); println(Other.b); println(Other.d); println(Other.e); println(Sib.a)
