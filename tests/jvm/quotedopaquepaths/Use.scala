package p:
  given TC[Int] = new TC[Int] { def n = "int" }

  object Ids:
    opaque type Id = Int
    opaque type Str <: String = String
    opaque type L[A] = List[A]
    given idTC: TC[Str] = new TC[Str] { def n = "str" }
    val a = List(T.kind[Id], T.kind[Ids.Id], T.kind[p.Ids.Id], T.kind[Ids.Str], T.kind[Ids.L[Ids.Id]], T.kind[Ids.L[Int]], T.kind[List[Ids.Id]], T.kind[Box[Ids.Id]])
    val b = List(T.rel[Ids.Id, Int], T.rel[Ids.Id, Id], T.rel[Ids.L[Int], List[Ids.Id]], T.rel[Ids.Str, String], T.rel[Ids.Id, AnyVal])
    val c = List(T.search[Ids.Id], T.search[Id], T.search[Ids.Str], T.search[String])
    val d = List(T.expr[Ids.Id](1), T.expr[Id](1), T.expr(1: Ids.Id), T.expr[Ids.L[Ids.Id]](Nil))
    val e = List(T.desc[Ids.Id], T.desc[Id], T.desc[Ids.Str])
    val f = List(T.made[Ids.Id], T.made[Id])
    object Nested:
      opaque type In = String
      val a = List(T.kind[Ids.Id], T.kind[Id], T.kind[Nested.In], T.kind[Ids.Nested.In], T.kind[In])
      val b = List(T.rel[Ids.Id, Int], T.rel[Ids.Nested.In, String])
    val g = List(T.kind[Nested.In], T.kind[Ids.Nested.In], T.rel[Nested.In, String])
    class C:
      val a = List(T.kind[Ids.Id], (() => T.kind[Ids.Id])(), T.search[Ids.Id])
      def m[X <: Ids.Id, Y >: Ids.Id] = List(T.kind[X], T.rel[X, Int], T.rel[Int, Y], T.rel[X, Ids.Id])
    val h = List(1).map(_ => T.kind[Ids.Id] + T.rel[Ids.Id, Int])
    inline def in[X]: String = T.kind[Ids.Id] + "," + T.kind[Id] + "," + T.kind[X] + "," + T.rel[X, Ids.Id] + "," + T.rel[X, Int]
    inline def in2: String = T.search[Ids.Id] + "," + T.search[Id]
    val i = in[Ids.Id] + " " + in2

  object Tests:
    val a = List(T.kind[Ids.Id], T.kind[Ids.Str], T.kind[Ids.L[Ids.Id]], T.kind[List[Ids.Id]], T.kind[Ids.Nested.In])
    val b = List(T.rel[Ids.Id, Int], T.rel[Ids.L[Int], List[Ids.Id]], T.rel[Ids.Str, String], T.rel[Ids.Id, AnyVal])
    val c = List(T.search[Ids.Id], T.search[Ids.Str])
    val e = List(T.desc[Ids.Id], T.desc[Ids.Str])
    val f = T.made[Ids.Id]
    val i = Ids.in[Ids.Id] + " " + Ids.in2
    val j = Ids.in[Int]

  object Main:
    def run(): Unit =
      println(Ids.a); println(Ids.b); println(Ids.c); println(Ids.d); println(Ids.e); println(Ids.f)
      println(Ids.Nested.a); println(Ids.Nested.b); println(Ids.g)
      val c = new Ids.C
      println(c.a); println(c.m); println(Ids.h); println(Ids.i)
      println(Tests.a); println(Tests.b); println(Tests.c); println(Tests.e); println(Tests.f); println(Tests.i); println(Tests.j)
object Use { def main(args: Array[String]): Unit = p.Main.run() }
