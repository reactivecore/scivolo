trait Dsl[U[_]] {
  def on: U[Int] = this.asInstanceOf[U[Int]]
  def to[A]: U[A] = this.asInstanceOf[U[A]]
}

class Def[O, G](val out: O, val tag: G) extends Dsl[[X] =>> Def[O, X]] {
  def build: Int = 3
  def result: O = out
}

trait Bound[F[X] <: Seq[X]] { def made: F[Int] }
class Lists[A](val first: A) extends Bound[[X] =>> List[X]] { def made: List[Int] = List(1, 2) }

trait Two[U[_, _]] { def two: U[Int, String] = this.asInstanceOf[U[Int, String]] }
class Pair[O, A, B](val out: O) extends Two[[X, Y] =>> Pair[O, X, Y]] { def name: String = s"pair $out" }

trait Co[+U[_]] { def co: U[Int] = this.asInstanceOf[U[Int]] }
class CoDef[+O, +G](val out: O) extends Co[[X] =>> CoDef[O, X]] { def build: Int = 4 }

object wildcardtycons {
  def built(d: Def[?, Int]): Int = d.build

  def main(args: Array[String]): Unit = {
    val d: Def[?, Int] = new Def[Int, Int](7, 1)
    println(d.on.build)
    println(d.on.on.build)
    println(d.to[String].build)
    println(d.on.result)
    println(d.on.out)
    println(built(d.on))

    val e: Def[? <: CharSequence, Int] = new Def("abc", 1)
    println(e.on.build)
    println(e.on.result.length)
    println(e.to[Long].out.length)

    val l: Bound[?] = new Lists("a")
    println(l.made.size)
    val p: Pair[?, Int, Int] = new Pair[Int, Int, Int](5)
    println(p.two.name)
    println(p.two.out)
    val c: CoDef[?, Int] = new CoDef[Int, Int](8)
    println(c.co.build)
    println(c.co.out)
  }
}
