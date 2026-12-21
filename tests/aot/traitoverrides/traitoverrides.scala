// Overridden methods of local traits that use values of the enclosing method (#1144); Scala Native ignores the
// overrides (docs/upstream-bugs.md, 100).
object traitoverrides {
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

  def outerConcrete(b: Int): Int = {
    trait B extends Concrete { override def z: Int = b + 1 }
    class K extends B
    new K().z + (new K(): Concrete).z
  }

  def overloads(a: Int, s: String): String = {
    trait B { def z: Int = a; def z(x: Int): Int = x * 2; def t: String = s + "!" }
    class K extends B
    val k = new K()
    s"${k.z} ${k.z(4)} ${k.t}"
  }

  def generic(a: Int): String = {
    trait A { def z[T](x: T, i: Int): String = s"A$a$x$i"; def s: String = z("g", 2) }
    class K extends A { override def z[T](x: T, i: Int): String = "K" + super.z(x, i + 1) }
    new K().s
  }

  def main(args: Array[String]): Unit = {
    println(ticket(1))
    println(stacked(1))
    println(bothCapture(1, 2))
    println(traitOverride(1, 2))
    println(outer(1))
    println(generic(1))
    println(outerConcrete(3))
    println(overloads(4, "s"))
  }
}
