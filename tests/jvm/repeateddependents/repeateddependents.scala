class Scope { type T; class In(val n: Int) }
trait Code[A] { type R; def read(as: Seq[A]): R }
object Sum extends Code[Int] { type R = Int; def read(as: Seq[Int]) = as.sum }

object repeateddependents {
  val ints = new Scope { type T = Int }
  def made: Scope = { println("made"); new Scope }

  def in(s: Scope, xs: Int*): s.In = new s.In(xs.sum)
  def all(s: Scope, xs: s.T*): List[s.T] = xs.toList
  def read[A](c: Code[A], xs: A*): c.R = c.read(xs)

  def main(args: Array[String]): Unit = {
    val i: ints.In = in(ints, 1, 2)
    println(i.n)
    println(in(new Scope { type T = Int }, 1, 2, 3).n)
    println(in(made, List(4, 5)*).n)
    println(in(xs = 1, s = ints).n)
    println(in(ints).n)
    val l: List[Int] = all(ints, 1, 2)
    println(l)
    println(read(Sum, 1, 2) + 1)
  }
}
