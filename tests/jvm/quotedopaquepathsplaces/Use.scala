package p:
  opaque type Top = Int
  val top = List(T.kind[Top], T.kind[p.Top], T.rel[p.Top, Int], T.search[p.Top], T.desc[Top])
  object InFile:
    val a = List(T.kind[Top], T.kind[p.Top], T.rel[p.Top, Int], T.search[p.Top])
    class D { val a = List(T.kind[Top], T.kind[p.Top]) }
  class Plain { val a = List(T.kind[Top], T.kind[p.Top]) }

  class K:
    opaque type Kt = Int
    val self: this.type = this
    val a = List(T.kind[Kt], T.kind[this.Kt], T.kind[self.Kt], T.rel[self.Kt, Int])
    def o(k: K) = List(T.kind[k.Kt], T.rel[k.Kt, Kt])
  object KO extends K:
    val z = List(T.kind[Kt], T.kind[KO.Kt], T.rel[KO.Kt, Int])
  trait Tr:
    opaque type Tt = String
    val a = List(T.kind[Tt], T.kind[Tr.this.Tt])
    object Inner { val a = List(T.kind[Tt], T.rel[Tt, String]) }

  class Comp(val x: Comp.Id):
    val a = List(T.kind[Comp.Id], T.rel[Comp.Id, Int], T.search[Comp.Id])
  object Comp:
    opaque type Id = Int
    def mk = new Comp(3)
    val a = List(T.kind[Comp.Id], T.rel[Comp.Id, Int], T.search[Comp.Id])

  class Outer:
    object Dyn:
      opaque type Id = Int
      val a = List(T.kind[Dyn.Id], T.kind[Outer.this.Dyn.Id], T.kind[Id], T.rel[Dyn.Id, Int])
    val b = List(T.kind[Dyn.Id], T.rel[Dyn.Id, Int])
    def l =
      object Loc:
        opaque type Id = Int
        val a = List(T.kind[Loc.Id], T.kind[Id], T.rel[Loc.Id, Int])
      Loc.a ++ List(T.kind[Loc.Id])

  object Main:
    def run(): Unit =
      println(top); println(InFile.a); println((new InFile.D).a); println((new Plain).a)
      val k = new K
      println(k.a); println(k.o(k)); println(KO.z)
      val t = new Tr {}
      println(t.a); println(t.Inner.a)
      println(Comp.mk.a); println(Comp.a)
      val o = new Outer
      println(o.Dyn.a); println(o.b); println(o.l)
object Use { def main(args: Array[String]): Unit = p.Main.run() }
