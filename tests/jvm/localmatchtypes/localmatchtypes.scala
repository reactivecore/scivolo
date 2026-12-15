trait T { type X; def x: X }
class I extends T { type X = Int; def x = 1 }
class Inv[A](val a: A)

object Test {
  type R[U] <: String = U match
    case Int => "a"
    case _ => "b"
  def pick(a: Any): String = "any"
  def pick(a: String): String = "string"
  val k: (x: T) => Inv[R[x.X]] = x => Inv[R[x.X]]("a".asInstanceOf[R[x.X]])

  def fc(x: Tuple): Tuple.Union[x.type] => Unit = _ => println("applied")
  def f[X <: Tuple](x: X) = { val t = x; fc(t) }

  def main(args: Array[String]): Unit = {
    println(pick(List(I()).map(k).head.a))
    val g = f((1, ""))
    println(g.isInstanceOf[AnyRef])
  }
}
