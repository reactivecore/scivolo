/** Value classes as results of `synchronized`, where they stay boxed until they are used. */
class Text(val s: String) extends AnyVal { def twice: String = s + s }
class Number(val n: Int) extends AnyVal { def +(other: Number): Number = new Number(n + other.n) }
class Box[T](val value: T) extends AnyVal
class Wrapped(val text: Any) extends AnyVal

object syncvalue {
  val lock = new Object
  def number(n: Int): Number = synchronized { if (n > 0) new Number(n) else zero() }
  def zero(): Number = new Number(0)
  def same(t: Text): Text = lock.synchronized(t)
  def boxed[T](value: T): Box[T] = lock.synchronized(new Box(value))
  def generic[T](value: T): T = lock.synchronized(value)
  def early(n: Int): Number = lock.synchronized { if (n > 1) return new Number(n); zero() }
  def failing(n: Int): Text =
    try lock.synchronized { if (n > 0) throw new IllegalStateException("failed"); new Text("fine") }
    catch { case e: IllegalStateException => new Text(e.getMessage) }

  def main(args: Array[String]): Unit = {
    println(lock.synchronized(new Text("v")).s)
    println(lock.synchronized(same(new Text("ab"))).twice)
    println((number(3) + number(-1) + lock.synchronized(synchronized(new Number(4)))).n)
    println(boxed("b").value.length + boxed(5).value)
    println(generic(new Number(6)).n)
    println((early(0).n, early(7).n, failing(0).s, failing(1).s))
    val any: Any = lock.synchronized(new Text("any"))
    println(any match { case t: Text => t.s; case _ => "other" })
    val texts = List(1, 2).map(i => lock.synchronized(new Text("t" + i)))
    println(texts.map(_.s))
    val unit: Any = lock.synchronized(new Wrapped(()))
    println(unit.asInstanceOf[Wrapped].text)
  }
}
