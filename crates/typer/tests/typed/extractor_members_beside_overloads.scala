class Casey[T](val a: T) {
  def isEmpty: Boolean = false
  def isEmpty(x: T): Boolean = ???
  def get: T = a
  def get(x: T): String = ???
}
object Casey { def unapply[T](a: Casey[T]) = a }

object Test {
  def main(args: Array[String]): Unit = {
    val c @ Casey(x) = new Casey(0)
    val n: Int = new Casey(1) match { case Casey(y) => y }
    assert(x == c.get && n == 1)
  }
}
