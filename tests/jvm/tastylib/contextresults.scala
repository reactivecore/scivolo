package ctxlib

object ContextResults:
  def plain(n: Int): String ?=> Int = (s: String) ?=> n + s.length

  @deprecated("old", "1.0")
  def annotated(n: Int): String ?=> Int = n

  def twice(n: Int): String ?=> Long ?=> Int = (s: String) ?=> (l: Long) ?=> n + s.length + l.toInt

  def wrapped(n: Int): String ?=> Long ?=> Int =
    val k = n
    k

  val stored: String ?=> Int = (s: String) ?=> s.length

  def viaVal: String ?=> Int = stored

  def notClosure(f: String ?=> Int): String ?=> Int = f

  def generic[T](x: T): T ?=> List[T] = (t: T) ?=> List(x, t)

class Holder:
  def member: Int ?=> String = (i: Int) ?=> i.toString
