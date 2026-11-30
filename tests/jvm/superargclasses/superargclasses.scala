class SuperArgWrap(val a: Any)

trait SuperArgSink:
  val out = new SuperArgWrap(new Object { override def toString = "o" }) {}

object superargclasses:
  def show(c: Class[?]): String = s"${c.getEnclosingClass} ${c.getEnclosingConstructor} ${c.getEnclosingMethod}"

  def main(args: Array[String]): Unit =
    println(show(new SuperArgSink {}.out.a.getClass))
    class Child extends SuperArgWrap(new Object {})
    println(show(new Child().a.getClass))
