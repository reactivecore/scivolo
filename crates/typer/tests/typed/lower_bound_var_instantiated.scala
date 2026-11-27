import scala.collection.mutable

class W[T](val t: T)
def res[T](using w: W[T]): T = w.t
def show[T](x: T)(f: W[T] ?=> String): String =
  given W[T] = new W(x)
  f

object P:
  def prepended = mutable.ArrayBuffer(1).prepended(2.0)
  def appended = mutable.ListBuffer(1).appended("s")
  def orElse = show(1)(Some(res).getOrElse("s").toString)
