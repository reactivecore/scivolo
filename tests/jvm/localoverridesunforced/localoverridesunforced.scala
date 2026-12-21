//> using options -Xmixin-force-forwarders:false
// Methods of local traits that override others without using values of the enclosing method, without forced mixin
// forwarders (#1144): the classes get no forwarders to them, as with dotty; a method that captures values gets
// one (#1273).
object declared { def apply(o: Any): String = o.getClass.getDeclaredMethods.map(_.getName).filterNot(_.contains("outer")).sorted.mkString("[", ",", "]") }

trait Abs { def z: Int; def s: Int = z }
trait Con { def w: Int = 1 }

object localoverridesunforced {
  def implementing(): Int = {
    trait A extends Abs { def z: Int = 5 }
    class K extends A
    println(declared(new K()))
    (new K(): Abs).s
  }

  def overriding(): Int = {
    trait A extends Con { override def w: Int = 5 }
    class K extends A
    println(declared(new K()))
    new K().w
  }

  def overridden(): Int = {
    trait A { def z: Int = 2; def s: Int = z }
    class K extends A { override def z: Int = 3 }
    class L extends A
    println(declared(new L()))
    new K().s + new L().s
  }

  def capturing(a: Int): Int = {
    trait A { def y: Int = a; def s: Int = y }
    class K extends A
    println(declared(new K()))
    new K().s
  }

  def main(args: Array[String]): Unit =
    println((implementing(), overriding(), overridden(), capturing(1)))
}
