// Methods of local traits that capture values beside overloads with as many parameters as they
// take values, in the class, a superclass, another trait, a subclass or a subtrait, beside a
// `@targetName`, overriding a generic method, and final ones calling themselves (#1273); private
// ones and overloads both taking values (#1276); lambdas for traits with a super call (#1271,
// upstream bug 122).
import scala.annotation.targetName

trait TopI { def z(x: Int): Int = 100 }
abstract class AC { def m(x: Int): Int = 50 }
trait G[T] { def g(t: T): Int = 1 }
trait SG { def apply(x: Int): Int = x }
trait SF extends SG { override def apply(x: Int): Int = super.apply(x) + 1; def h(x: Int): Int }

object liftedoverloads {
  def inClass(a: Int): String = {
    trait B { def m: Int = a; def call: Int = m }
    class K extends B { def m(x: Int): Int = 1000 + x }
    val k = new K
    s"${k.m} ${k.call} ${k.m(1)} ${(k: B).m}"
  }

  def twoValues(a: Int, b: Int): String = {
    trait B { def m: Int = a + b; def call: Int = m }
    class K extends B { def m(x: Int, y: Int): Int = 1000 }
    val k = new K
    s"${k.m} ${k.call} ${k.m(1, 2)}"
  }

  def mixedOuter(a: Int): String = {
    trait B { def z: Int = a; def call: Int = z }
    class K extends B with TopI
    val k = new K
    s"${k.z} ${k.call} ${k.z(1)} ${(k: TopI).z(2)}"
  }

  def baseOuter(a: Int): String = {
    trait B extends TopI { def z: Int = a; def call: Int = z }
    class K extends B
    val k = new K
    s"${k.z} ${k.call} ${k.z(1)}"
  }

  def superClass(a: Int): String = {
    trait B { def m: Int = a; def call: Int = m }
    class K extends AC with B
    val k = new K
    s"${k.m} ${k.call} ${k.m(1)} ${(k: AC).m(2)}"
  }

  def localMixed(a: Int): String = {
    trait B { def m: Int = a; def call: Int = m }
    trait C { def m(x: Int): Int = 60 + x }
    class K extends B with C
    class L extends C with B
    s"${new K().m} ${new K().call} ${new K().m(1)} ${new L().call} ${(new L(): C).m(2)}"
  }

  def anonymous(a: Int): String = {
    trait B { def m: Int = a; def call: Int = m }
    s"${new B { def m(x: Int): Int = 90 + x }.call}"
  }

  def subTrait(a: Int): String = {
    trait B { def m: Int = a; def call: Int = m }
    trait C extends B { def m(x: Int): Int = 80 + x }
    class K extends C
    s"${new K().m} ${new K().call} ${new K().m(1)}"
  }

  def target(a: Int): String = {
    trait B { @targetName("zz") def z: Int = a; def zz(x: Int): Int = x + 7; def call = z }
    class K extends B
    val k = new K
    s"${k.z} ${k.zz(1)} ${k.call}"
  }

  def generic(a: Int): String = {
    trait B extends G[String] { override def g(t: String): Int = a + 10 }
    class K extends B
    val k = new K
    s"${k.g("y")} ${(k: G[String]).g("z")}"
  }

  def tailCalls(a: Int): String = {
    trait B { @annotation.tailrec final def loop(n: Int, acc: Int): Int = if (n == 0) acc else loop(n - 1, acc + a) }
    trait C { final def loop(n: Int): Int = if (n == 0) a else loop(n - 1); def call = loop(1000000) }
    class K extends B
    class L extends C { def loop(n: Int, m: Int): Int = 7 }
    s"${new K().loop(1000000, 0)} ${new L().call} ${new L().loop(1, 2)}"
  }

  def privateOverload(a: Int): String = {
    trait B { private def z: Int = a; def z(x: Int): Int = x * 2; def t: Int = z }
    class K extends B
    val k = new K
    s"${k.t} ${k.z(4)}"
  }

  def overloadsTakingValues(a: Int, b: Int): String = {
    trait B {
      def z(x: Int): Int = a + b + x
      def z(x: Int, y: Int): Int = a * x * y
      private def p(x: Int): Int = a + b + x
      private def p(x: Int, y: Int): Int = a * x * y
      def q: Int = p(1) + p(2, 3)
    }
    class K extends B
    val k = new K
    s"${k.z(1)} ${k.z(2, 3)} ${k.q}"
  }

  def superLambda(b: Int): Int = {
    trait G { def apply(x: Int): Int = x }
    trait F extends G { override def apply(x: Int): Int = super.apply(x) + 1; def h(x: Int): Int }
    val f: F = x => x * b
    val g: SF = x => x * b
    f(1) + f.h(2) + 10 * (g(1) + g.h(2))
  }

  def main(args: Array[String]): Unit = {
    println(inClass(4))
    println(twoValues(4, 5))
    println(mixedOuter(4))
    println(baseOuter(4))
    println(superClass(4))
    println(localMixed(4))
    println(anonymous(4))
    println(subTrait(4))
    println(target(4))
    println(generic(4))
    println(tailCalls(1))
    println(privateOverload(4))
    println(overloadsTakingValues(4, 5))
    println(superLambda(3))
  }
}
