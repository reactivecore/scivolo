class Gen(val x: Int):
  private class Impl extends Helpers(x, "b"), Body(x.toLong * 10000000000L), Sync:
    def show: String = s"$a $b $p"
  private val impl = new Impl()
  def run(): String = impl.skel + " " + impl.z

class Box extends Boxed[String]("s", 21)

class Sum extends Curried(1)(2)

object Inlining:
  private class Inline(rec: String) extends Collector(rec):
    def traverse(t: Int): Unit = println(name + t)
  def run(): Unit = Inline("r").traverse(1)

@main def traitparams =
  println(Gen(3).run())
  val box = Box()
  println(s"${box.item} ${box.twice}")
  val sum = Sum()
  println(s"${sum.x} ${sum.y} ${sum.sum}")
  Inlining.run()
