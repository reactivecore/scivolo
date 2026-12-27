// Casts to and from refinements of value classes: `K { type V = Int }` is unboxed as `K`.
class K(val name: String) extends AnyVal {
  type V
  def twice = name + name
}
class N(val n: Int) extends AnyVal { type V }
class L[A](val a: A) extends AnyVal { type V }
class ann extends annotation.StaticAnnotation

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
  def bounded[T <: K { type V = Int }](t: T): T = t
  def cast[T <: R](k: K): T = k.asInstanceOf[T]
  def annotated(k: K): R @ann = k.asInstanceOf[(K { type V = Int }) @ann]
  def list[A](l: L[A]): L[A] { type V = A } = l.asInstanceOf[L[A] { type V = A }]
  def single(k: K): k.type { type V = Int } = k.asInstanceOf[k.type { type V = Int }]
  def boundedSingle(k: K): String = { def in[T <: k.type](t: T): String = t.name + t.twice; in(k) }
  def rec(k: K): K { type V; def x: V } = k.asInstanceOf[K { type V; def x: V }]

  def main(args: Array[String]): Unit = {
    println(id(plain(new K("x"))).twice + ofAny(new K("y")).name + num(new N(3)).n + matched(new K("z")))
    println(aux[Int]("a").name)
    val xs = List(plain(new K("q")))
    println(xs.map(_.name).mkString + xs.head.twice)
    val r: R = new K("a").asInstanceOf[R]
    println(bounded(r).twice + bounded[R](r).name + cast[R](new K("c")).name + annotated(new K("d")).name)
    println(list(new L(3)).a + 1)
    println(rec(new K("e")).name)
    println(single(r).name + List(single(r)).head.twice + boundedSingle(r))
    println((r == new K("a"), r.hashCode == "a".hashCode))
    println(Array[R](plain(new K("w"))).head.name)
  }
}
