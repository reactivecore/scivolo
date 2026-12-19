/** Constructor parameters in trait arguments, read there, in lambdas and in classes, and in local classes of secondary constructors. */
object paramsintraitargs {
  class B(val n: Int) { def get: Int = n }
  trait T(val t: Int)
  trait U(val u: Int) extends T
  abstract class Hook { def hook(): Unit; hook() }

  class Direct(var c: Int) extends Hook with T(c) { def hook() = c += 10 }
  class InLambda(var c: Int) extends Hook with T(List(1).map(x => x + c).head) { def hook() = c += 10 }
  class InClass(var c: Int) extends Hook with T({ class L { def g = { c += 1; c } }; new L().g + c }) { def hook() = c += 10 }
  class Value(val c: Int) extends B(1) with T(c + 1)
  class Over extends Value(4) { override val c = 9 }
  class ValueInClass(val c: Int) extends B(1) with T({ class L { def g = c }; new L().g })
  class OverInClass extends ValueInClass(4) { override val c = 9 }
  class Anonymous(c: Int) extends B(1) with T(new B(c) { override def get = super.get + c }.get)
  class Inner(val c: Int) extends B(1) with T({ object o { def g = c }; o.g + new T(c) {}.t })
  class Generic[A](val c: A) extends B(1) with T({ class L { def g = c.toString.length }; new L().g })
  class ByName(c: => Int) extends B(1) with T({ class L { def g = c + c }; new L().g })
  class Using(c: Int)(using k: Ordering[Int]) extends B(1) with T(new B(c) { override def get = if (k.lt(c, 5)) n + c else 0 }.get)
  class Two(c: Int) extends B(1) with T({ class L { def g = c }; new L().g }) with U({ class L { def g = c * 2 }; new L().g })
  class Forwarded(n: Int) extends B(n) with T({ class L { val g = n }; object o { def g = n }; new L().g + o.g + new B(n) { override def get = super.get + 1 }.get })
  class ForwardedTwice(n: Int) extends Forwarded(n) with U({ class L { def g = n }; new L().g + n }) { def m = n }
  class Outer(o: Int) { class C(c: Int) extends B(1) with T({ class L { def g = c + o }; new L().g }) }

  class Secondary(val c: Int) extends B(1) with T(c) {
    def this(s: String) = {
      this(s.length)
      var v = s.length
      class L(k: Int) { def m = s.length + k + c; def n = { class M { def z = { v += 1; v + m } }; new M().z } }
      object O { val q = s }
      println(s"${new L(2).m} ${new L(3).n} $v ${O.q}")
    }
  }

  def main(args: Array[String]): Unit = {
    val ts = List[T](new Direct(4), new InLambda(4), new InClass(4), new Value(4), new Over, new ValueInClass(4), new OverInClass, new Anonymous(4),
      new Inner(4), new Generic("abcd"), new ByName({ println("by name"); 4 }), new Using(4), new Two(4), { val o = new Outer(3); new o.C(4) }, new Secondary("abc"))
    println(ts.map(_.t)); println(new Two(4).u)
    val f = new ForwardedTwice(4); println(s"${f.t} ${f.u} ${f.m}")
  }
}
