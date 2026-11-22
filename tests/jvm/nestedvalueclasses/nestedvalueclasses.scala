class V(val i: Int) extends AnyVal
class G[A](val a: A) extends AnyVal

object Nestedvalueclasses:
  def f(z: G[V]): Int = z.a.i
  def wrap(v: V): G[V] = new G(v)
  def boxed(z: G[Int]): Int = z.a + 1
  def nested(z: G[G[V]]): Int = z.a.a.i

  def main(args: Array[String]): Unit =
    println(f(new G(new V(4))))
    println(wrap(new V(5)).a.i)
    println(boxed(new G(6)))
    println(nested(new G(new G(new V(7)))))
    println(List(new G(new V(8))).map(_.a.i))
