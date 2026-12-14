import scala.reflect.Selectable.reflectiveSelectable

trait Env { type Q }
trait Read { def m: Int }
object SelfStructuralSetters:
  var n: Int = 100
  trait S8 { self: Env { def n: Int; def n_=(i: Int): Unit } => def inc(): Int = { n = n + 1; n } }
  class C extends Env, S8 { type Q = Int; var n: Int = 1 }

  trait Vars { self: Env { var n: Int } =>
    def all(): Int = { n = n + 1; this.n = this.n * 10; self.n = self.n + 3; Vars.this.n = n - 1; n }
    class Inner { def up(): Unit = n = n + 100 }
  }
  class D extends Env, Vars { type Q = Int; var n: Int = 1 }

  trait OnlySetter { self: Read { def m_=(i: Int): Unit } => def up(): Int = { m = m + 1; this.m = m + 1; self.m = m + 1; m } }
  class E extends Read, OnlySetter { var m: Int = 5 }

  class Holder(val env: Env { var n: Int })
  def holder(h: Holder): Holder = { println("held"); h }

  def main(args: Array[String]): Unit =
    println(new C().inc())
    println(n)
    val d = new D
    println(d.all())
    new d.Inner().up()
    println(d.n)
    println(new E().up())
    val h = new Holder(new C)
    h.env.n = 8
    println(h.env.n)
    holder(h).env.n = 9
    println(h.env.n)
