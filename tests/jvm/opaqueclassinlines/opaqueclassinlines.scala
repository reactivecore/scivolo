object refined {
  opaque type Pos = Int

  trait Factory {
    def base: Pos = 1
    inline def viaThis: Pos = base
    inline def twice: Pos = viaThis + viaThis
    inline def plus(p: Pos): Pos = refined.next(p) + twice
  }
  object Pos extends Factory { def inside: Pos = twice }

  class C(val n: Int) {
    inline def one: Pos = n
    transparent inline def boxed = new Box(n)
    inline def both(other: C): (Pos, Pos) = (other.one, one)
    def own: Pos = one
  }
  class Box(val content: Pos)

  inline def next(p: Pos): Pos = p + 1
  def use(c: C): Int = c.one + Pos.twice
}

class Scope(val offset: Int) {
  opaque type Pos = Int
  class C(val n: Int) { inline def one: Pos = n + offset }
  def three: Pos = new C(3).one
  def int(p: Pos): Int = p
}

object ordered {
  println("ordered")
  opaque type Pos = Int
  trait Factory { def base: Pos = 1; inline def plus(p: Pos): Pos = p + base }
  object Pos extends Factory { println("Pos") }
  def five: Pos = 5
}

object opaqueclassinlines {
  def main(args: Array[String]): Unit = {
    println(refined.Pos.viaThis)
    println(refined.Pos.plus(refined.Pos.inside))
    val c = new refined.C(4)
    println(c.one)
    println(c.boxed.content)
    println(c.both(new refined.C(5)))
    println(new refined.C(6).own)
    println(refined.use(c))
    val scope = new Scope(2)
    val inner = new scope.C(4)
    println(scope.int(inner.one) + scope.int(scope.three))
    println(ordered.Pos.plus(ordered.five))
  }
}
