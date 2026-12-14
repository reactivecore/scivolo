trait Wrap[C <: Ctx & Singleton]:
  val ctx: C
  def x: ctx.inner.X

class Ctx(name: String):
  object inner:
    class X
    extension (self: X) def describe: String = s"x of $name"

object innerextensions:
  def wrap(c: Ctx): Wrap[c.type] = new Wrap[c.type]:
    val ctx: c.type = c
    def x = new ctx.inner.X

  def names(c: Ctx)(wraps: List[Wrap[c.type]]): List[String] = wraps.map(w => w.x.describe)

  def main(args: Array[String]): Unit =
    val c = Ctx("c")
    println(names(c)(List(wrap(c), wrap(c))))
