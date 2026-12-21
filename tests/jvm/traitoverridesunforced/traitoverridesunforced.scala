//> using options -Xmixin-force-forwarders:false
// Overridden methods of local traits that use values of the enclosing method, without forced mixin forwarders
// (#1144): each class implementing one through a local trait gets a forwarder.
object traitoverridesunforced {
  def chain(a: Int, b: Int, c: Int): Int = {
    trait A { def z: Int = a; def s: Int = z }
    trait B extends A { override def z: Int = super.z + b }
    trait C extends B { override def z: Int = super.z * c }
    class K extends C
    class L extends B { override def z: Int = super.z + 1000 }
    new K().s + new L().s
  }

  def ticket(a: Int): Int = {
    trait B { def z: Int = a; def s: Int = z }
    class K extends B { override def z: Int = 100 }
    class L extends B
    new K().s + new L().s
  }

  trait Outer { def z: Int; def s: Int = z }

  def outer(a: Int): Int = {
    trait A extends Outer { def z: Int = a }
    class K extends A
    (new K(): Outer).s
  }

  def main(args: Array[String]): Unit =
    println((chain(1, 2, 3), ticket(1), outer(1)))
}
