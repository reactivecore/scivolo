class W[T](val t: T)
def res[T](using w: W[T]): T = w.t
extension [T](x: T) def show(f: W[T] ?=> String): Unit =
  given W[T] = new W(x)
  println(f)

@main def Test(): Unit =
  5.show(res.getClass.getName)
  1.5.show(res.getClass.getName)
