// Overridden methods of local traits that use values of the enclosing method (#1144). dotty ignores the overrides
// (docs/upstream-bugs.md, 100) and fails on `diamond`; the expected output keeps them.
object traitoverridecaptures {
  def ticket(a: Int): Int = {
    trait B { def z: Int = a; def s: Int = z }
    class K extends B { override def z: Int = 100 }
    new K().s
  }

  def stacked(a: Int): Int = {
    trait A { def z: Int = a; def s: Int = z }
    trait B extends A { override def z: Int = super.z + 10 }
    class K extends B
    new K().s
  }

  def bothCapture(a: Int, b: Int): Int = {
    trait A { def z: Int = a; def s: Int = z }
    class K extends A { override def z: Int = a + b + 100 }
    new K().s
  }

  def traitOverride(a: Int, b: Int): Int = {
    trait A { def z: Int = a; def s: Int = z }
    trait B extends A { override def z: Int = b }
    class K extends B
    new K().s
  }

  trait Outer { def z: Int; def s: Int = z }

  def outer(a: Int): Int = {
    trait A extends Outer { def z: Int = a }
    class K extends A
    (new K(): Outer).s
  }

  trait Concrete { def z: Int = 100 }

  def overloads(a: Int, s: String): String = {
    trait B { def z: Int = a; def z(x: Int): Int = x * 2; def t: String = s + "!" }
    class K extends B
    val k = new K()
    s"${k.z} ${k.z(4)} ${k.t}"
  }

  def outerConcrete(b: Int): Int = {
    trait B extends Concrete { override def z: Int = b + 1 }
    class K extends B
    new K().z + (new K(): Concrete).z
  }

  def params(a: Int): String = {
    trait A { def z(x: Int, y: String): String = s"A$a$x$y"; def s: String = z(1, "p") }
    class K extends A { override def z(x: Int, y: String): String = s"K$x$y" }
    class L extends A
    new K().s + " " + new L().s + " " + new K().z(2, "q")
  }

  def generic(a: Int): String = {
    trait A { def z[T](x: T): String = s"A$a$x"; def s: String = z[String]("g") + z(3) }
    trait B extends A { override def z[T](x: T): String = "B" + super.z(x) }
    class K extends B
    new K().s
  }

  def chain(a: Int, b: Int, c: Int): Int = {
    trait A { def z: Int = a; def s: Int = z }
    trait B extends A { override def z: Int = super.z + b }
    trait C extends B { override def z: Int = super.z * c }
    class K extends C
    class L extends B { override def z: Int = super.z + 1000 }
    new K().s + new L().s
  }

  def lazyOverride(a: Int): Int = {
    trait A { def z: Int = a; def s: Int = z }
    trait B extends A { override lazy val z: Int = { println("once"); a + 1 } }
    val b = new B {}
    b.s + b.s + (b: A).z
  }

  def diamond(a: Int): Int = {
    trait Z { def z: Int; def s: Int = z }
    trait A extends Z { def z: Int = a }
    trait B extends Z { override lazy val z: Int = a + 1 }
    class K extends A with B
    (new K: A).z + new K().s
  }

  def anonymous(a: Int, b: Int): Int = {
    trait A { def z: Int = a; def s: Int = z * 10 }
    val x = new A { override def z: Int = b + a }
    val y = new A {}
    x.s + y.s
  }

  def classSuper(a: Int): Int = {
    trait A { def z: Int = a; def s: Int = z }
    class K extends A { override def z: Int = super.z + 1 }
    new K().s
  }

  def byVal(a: Int): Int = {
    trait A { def z: Int = a; def s: Int = z }
    class K(override val z: Int) extends A
    new K(7).s
  }

  def unit(a: Int): Unit = {
    trait A { def z(): Unit = println(s"A$a"); def s(): Unit = z() }
    class K extends A { override def z(): Unit = { println("K"); super.z() } }
    new K().s()
  }

  abstract class Base { def z: Int; def s: Int = z }

  def abstractBase(a: Int, b: Int): Int = {
    trait A extends Base { def z: Int = a }
    class K extends Base with A { override def z: Int = b }
    class L extends Base with A
    (new K(): Base).s + (new L(): Base).s
  }

  def nested(a: Int): Int = {
    trait A {
      def z: Int = a
      def s: Int = { def inner = z; List(1, 2).map(_ => inner).sum }
    }
    class K extends A { override def z: Int = 50 }
    new K().s
  }

  def inner(a: Int): Int = {
    trait Q { def m(b: Int): Int = { val r = new Q { override def m(c: Int) = c + a + b }; r.m(2) } }
    class K extends Q
    new K().m(1)
  }

  def main(args: Array[String]): Unit = {
    println((ticket(1), stacked(1), bothCapture(1, 2), traitOverride(1, 2), outer(1), inner(4)))
    println(outerConcrete(3))
    println(overloads(4, "s"))
    println(params(1))
    println(generic(1))
    println(chain(1, 2, 3))
    println(lazyOverride(1))
    println(diamond(1))
    println(anonymous(1, 2))
    println(classSuper(1))
    println(byVal(1))
    unit(1)
    println(abstractBase(1, 2))
    println(nested(1))
  }
}
