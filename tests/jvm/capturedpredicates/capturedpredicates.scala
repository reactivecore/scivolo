trait Pred[-T] { def test(t: T): Boolean }
final class Opt[+A](val x: A)
object Opt { def some[A](x: A): Opt[A] = new Opt(x) }

class Builder[T] {
  def onMessage[M <: T](t: Class[M], test: Pred[? >: M]): String = withMessage(Opt.some(t), Opt.some(test))
  private def withMessage[M <: T](t: Opt[Class[M]], test: Opt[Pred[M]]): String =
    t.x.getSimpleName + " " + test.x.test(null.asInstanceOf[M])
}

/** Values whose type has a wildcard, inferred as singletons where only their capture conforms. */
object capturedpredicates {
  def direct[M](test: Pred[? >: M]): Opt[Pred[M]] = new Opt(test)
  def main(args: Array[String]): Unit = {
    println(new Builder[Any]().onMessage[String](classOf[String], (s: String) => s == null))
    println(direct[String]((a: Any) => a == "x").x.test("x"))
  }
}
