import scala.reflect.Selectable.reflectiveSelectable

trait Env { type Q }
trait S8 { self: Env { def extra: Int } => def r8 = extra + 1 }
trait Sv { self: Env { val v: CharSequence; def m(i: Int): Any } => def r9 = s"$v${m(3)}" }
type Both = Env { def extra: Int } & Env { def more: String }
trait S10 { self: Both => def r10 = more + extra }
trait S11 { self: Env { type Q <: Int; def q: Q } => def r11: Int = q + 1 }
trait HasExtra { def extra = 20 }
class Ext[T](val extra: T)
trait Outer[T] { def o: T; trait S12 { self: Env { def extra: T } => def r12: T = extra } }

object Own extends Env, S8, Sv { type Q = Int; def extra = 10; val v = "v"; def m(i: Int) = i * 2 }
object Inherits extends HasExtra, Env, S8 { type Q = Int }
object Field extends Ext(30), Env, S8 { type Q = Int }
object Meets extends Env, S10 { type Q = Int; def extra = 1; def more = "m" }
object Member extends Env, S11 { type Q = Int; def q = 41 }
object OuterInt extends Outer[Int]:
  def o = 7
  object In extends Env, S12 { type Q = Int; def extra = o * 2 }
class Cls extends Env, S8 { type Q = Int; def extra = later; def later = 50 }
class WithSelf extends Env, S8 { self: HasExtra => type Q = Int }

object Shadowing:
  def extra: Int = 99
  trait Inner { self: Env { def extra: Int; def m(i: Int): Int } =>
    class In { def deep = extra + m(1) }
    def r = { val f = () => new In().deep; f() }
  }
  object Impl extends Env, Inner { type Q = Int; def extra: Int = 1; def m(i: Int) = i * 10 }

object Source { val extra: Int = 5 }
trait Importing { self: Env { def extra: Int } =>
  import Source.extra
  def r: Int = extra
}
object Imported extends Env, Importing { type Q = Int; def extra: Int = 2 }

object ShadowingInherited:
  def extra: Int = 99
  trait Inner { self: AnyRef { def extra: Int } => def r: Int = extra }
  class Impl extends HasExtra, Inner

object ShadowingTypes:
  type P = String
  trait Inner { self: Env { type P = Int } =>
    class In { def next(x: P): P = x + 1 }
    def r(x: Any): Any = x match { case p: P => new In().next(p); case _ => "other" }
  }
  object Impl extends Env, Inner { type Q = Int; type P = Int }

trait AnyVar { self: Env { val v: Any } => def r: Any = v }
object Var extends Env, AnyVar { type Q = Int; var v = 3 }

class Ps(val i: Int)
object Ps { extension (p: Ps) def extra: Int = p.i + 1000 }
trait ImplicitScope { self: Env { def extra: Int } => def r = Ps(3).extra + extra }
object Scoped extends Env, ImplicitScope { type Q = Int; def extra = 2 }

class Bx[X](val n: Int) { type S = Bx[X]; def s: S = Bx[X](n + 1); override def toString = s"Bx($n)" }
class Tt(val t: String) { type T = String; def mk: Tt = Tt(t + "!") }
class Jj { type J = Int; def j: J = 9 }
class Hj { type I = Jj; val i: I = Jj() }

object refinedselves:
  def chained[F[X] <: AnyRef { type S = F[X]; def s: S }](x: F[Int]): Any = x.s.s
  def made[A <: AnyRef { type T; val t: T; def mk: A }](x: A): Any = { val y = x.mk; val t: y.T = y.t; (t, y.mk.t) }
  def bounded(e: Env { type Q <: Int; def q: Q }): Int = e.q + 1
  def inner(x: AnyRef { type I <: AnyRef { def extra: Int }; def i: I }): Int = x.i.extra
  def nested(x: AnyRef { type I <: AnyRef { type J; def j: J }; val i: I }): Any = x.i.j

  def main(args: Array[String]): Unit =
    println(Own.r8)
    println(Own.r9)
    println(Inherits.r8)
    println(Field.r8)
    println(Meets.r10)
    println(Member.r11)
    println(OuterInt.In.r12)
    println(new Cls().r8)
    println((new WithSelf with HasExtra).r8)
    println(new Env with S8 { type Q = Int; def extra = 60 }.r8)
    println(Shadowing.Impl.r)
    println(Imported.r)
    println(bounded(Member))
    println(inner(new { type I = HasExtra; def i = new HasExtra {} }))
    println(chained[Bx](Bx(1)))
    println(made[Tt](Tt("t")))
    println(nested(Hj()))
    println(new ShadowingInherited.Impl().r)
    println((ShadowingTypes.Impl.r(1), ShadowingTypes.Impl.r("a")))
    println(Var.r)
    println(Scoped.r)
