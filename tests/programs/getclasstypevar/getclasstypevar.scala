class W[T](val t: T)

object getclasstypevar {
  def res[T](using w: W[T]): T = w.t

  extension [T](x: T)
    def show(f: W[T] ?=> String): Unit =
      given W[T] = new W(x)
      println(f)

  def main(args: Array[String]): Unit = {
    5.show(res.getClass.getName)
    1.5.show(res.getClass.getName)
    'c'.show(res.getClass.getName)
    "s".show(res.getClass.getName)
  }
}
