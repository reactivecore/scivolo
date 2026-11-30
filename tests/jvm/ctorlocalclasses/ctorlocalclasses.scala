trait T { def v: Int }

class C(a: Int):
  private val x: T =
    object LocalObj extends T { def v = a }
    LocalObj
  private val z: T =
    class Z extends T { def v = 3 }
    new Z
  val all = List(x, z)

object ctorlocalclasses:
  def main(args: Array[String]): Unit =
    for t <- C(7).all do
      val c = t.getClass
      println(s"${t.v} ${c.getEnclosingMethod} ${c.getEnclosingConstructor} ${c.getEnclosingClass.getSimpleName}")
