class G[A](val a: A) extends AnyVal

class E[T <: 3, U <: T]:
  def f(g: G[T]): G[T] = g
  def h(g: G[U]): G[U] = g

object Boundvalueclasses:
  def f[T <: Int](g: G[T]): G[T] = g
  def h[T <: String](g: G[T]): G[T] = g

  def main(args: Array[String]): Unit =
    println(f(new G(3)).a)
    println(h(new G("s")).a)
    for name <- List("f", "h") do
      val m = getClass.getMethods.find(_.getName == name).get
      println(m.toGenericString)
    for name <- List("f", "h") do
      println(classOf[E[?, ?]].getMethods.find(_.getName == name).get.toGenericString)
