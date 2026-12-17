class G[A](a: A) { def get: A = a; val v: Int = 3; def d: Int = 4 }
object RefParens6 {
  type O = G[Int] { def get(): Int; def v(): Int; def d(): Int }
  def f(o: O): Int = o.get() + o.v + o.d()
  def main(args: Array[String]): Unit = println(f(new G(7).asInstanceOf[O]))
}
