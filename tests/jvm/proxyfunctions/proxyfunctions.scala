class Top(val i: Int) { override def toString = s"Top($i)" }
class Gen[T](val t: T) { override def toString = s"Gen($t)" }
class Two[A, B](val a: A, val b: B) { override def toString = s"Two($a, $b)" }
class Multi(val s: String) {
  def this(i: Int) = this("int " + i)
  override def toString = s"Multi($s)"
}
class Zero { override def toString = "Zero" }
class Curried(val a: Int)(val b: String) { override def toString = s"Curried($a, $b)" }
class Ctx(val n: Int)
class Using(val a: Int)(using val c: Ctx) { override def toString = s"Using($a, ${c.n})" }
class Bound[T: Ordering](val a: T) { override def toString = s"Bound($a)" }
class Def(val a: Int, val b: Int = 7) { override def toString = s"Def($a, $b)" }
class Var(val a: Int*) { override def toString = s"Var(${a.sum})" }
class Name(a: => Int) { def twice = a + a }
class Comp(val i: Int) { override def toString = s"Comp($i)" }
object Comp { val x = 1 }
trait Sam { def make(i: Int): Top }

object Outer {
  class Inner(val i: Int) { override def toString = s"Inner($i)" }
}
class Path { class In(val i: Int) { override def toString = s"In($i)" } }

object proxyfunctions {
  given Ctx = new Ctx(5)
  def app[A, B](a: A, f: A => B): B = f(a)
  def main(args: Array[String]): Unit = {
    val f1 = Top(_)
    println(f1(1))
    val f2 = Top.apply
    println(f2(2))
    println(List(1).map(Top(_)))
    println(List(1).map(Top.apply))
    val f3: Int => Top = Top.apply
    val f4: Int => Top = Top(_)
    println((f3(3), f4(4)))
    val f5: Int => Gen[Int] = Gen(_)
    println(f5(5))
    println(List(1).map(Gen(_)))
    println(List(1).map(Multi(_)))
    val f6: Int => Multi = Multi(_)
    println(f6(6))
    println(List((1, "a")).map(Two(_, _)))
    println(List(1).map(Using(_)))
    println(List(1).map(Bound(_)))
    println(List(1).map(Def(_)))
    println(List(1).map(Var(_)))
    println(List(1).map(Curried(_)("c")))
    val p = new Path
    println(List(1).map(p.In(_)))
    println(List(1).map(p.In.apply))
    println(List(1).map(Outer.Inner.apply))
    println(List(1).map(Outer.Inner(_)))
    println(app(1, Top.apply))
    val u = Using.apply
    println(u(1))
    val g = Two[Int, String](_, _)
    println(g(1, "b"))
    val h = Two(_: Int, _: String)
    println(h(1, "b"))
    println(List(1).map(Comp(_)))
    println(List(1).map(Comp.apply))
    println(Comp.apply(2))
    val gt = Gen.apply[Int](_)
    println((gt(3), app("s", Gen[String](_: String)), Gen.apply("a"), Gen.apply[Long](4)))
    println(Multi.apply("m"))
    println((Zero.apply(), Top.apply.andThen(_.i)(3)))
    val z: () => Zero = Zero.apply
    println(z())
    println((p.In.apply(3), Outer.Inner.apply(4)))
    val s: Sam = Top(_)
    println(s.make(8))
    val s2: Sam = Top.apply
    println(s2.make(8))
    println(Top.apply(9))
    val x2 = (a: Int) => Top.apply(a)
    println(x2(1))
    val n = Name.apply
    println(n(4).twice)
    val d = Def.apply
    println(d(1, 2))
    println(List(StringBuilder("a")).map(_.append("b")))
    val sb = java.lang.StringBuilder(_: String)
    println(sb("x"))
    val th = Thread(_: Runnable)
    println(th(null).isAlive)
    val e = IllegalStateException(_: String)
    println(e("m").getMessage)
  }
}
