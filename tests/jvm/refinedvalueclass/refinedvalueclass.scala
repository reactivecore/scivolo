// Casts to and from refinements of value classes: `K { type V = Int }` is unboxed as `K`.
class K(val name: String) extends AnyVal {
  type V
  def twice = name + name
}
class N(val n: Int) extends AnyVal { type V }

object Test {
  type R = K { type V = Int }
  type Aux[A] = K { type V = A }

  def id(k: R): R = k
  def plain(k: K): R = k.asInstanceOf[K { type V = Int }]
  def aux[A](name: String): Aux[A] = new K(name).asInstanceOf[Aux[A]]
  def ofAny(a: Any): R = a.asInstanceOf[R]
  def num(n: N): N { type V = Int } = n.asInstanceOf[N { type V = Int }]
  def matched(a: Any): String = a match {
    case k: K => k.asInstanceOf[R].twice
    case _ => "no"
  }

  def main(args: Array[String]): Unit = {
    println(id(plain(new K("x"))).twice + ofAny(new K("y")).name + num(new N(3)).n + matched(new K("z")))
    println(aux[Int]("a").name)
    val xs = List(plain(new K("q")))
    println(xs.map(_.name).mkString + xs.head.twice)
    println(Array[R](plain(new K("w"))).head.name)
  }
}
