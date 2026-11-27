class Gen(val x: Int):
  private class Impl extends Helpers(x, "b"), Body(x.toLong * 10000000000L), Sync:
    def show: String = s"$a $b $p"
  private val impl = new Impl()
  def run(): String = impl.skel + " " + impl.z

class Box extends Boxed[String]("s", 21)

class Box2 extends Boxed[Int](4, 5)

class Sum extends Curried(1)(2)

class Counter extends Cell(1)

def arg(s: String): String = { println("arg " + s); s }

class Diamond extends Logged(arg("d")), Twice:
  println("Diamond body")

object Inlining:
  private class Inline(rec: String) extends Collector(rec):
    def traverse(t: Int): Unit = println(name + t)
  def run(): Unit = Inline("r").traverse(1)

class MockInput extends Input:
  private var stored = "initial"
  def value: String = stored
  def value_=(v: String): Unit = stored = v

def assignValue(e: Input, v: String): Unit = e.value = v

@main def traitlib =
  println(Gen(3).run())
  val box = Box()
  println(s"${box.item} ${box.twice}")
  val sum = Sum()
  println(s"${sum.x} ${sum.y} ${sum.sum}")
  Inlining.run()
  val box2 = Box2()
  println(s"${box2.item} ${box2.twice}")
  val counter = Counter()
  counter.bump()
  counter.c = counter.c * 10
  println(counter.bump())
  val d = Diamond()
  println(s"${d.w} ${d.lz} ${d.lz} ${d.tag}")
  val input = MockInput()
  assignValue(input, "direct")
  println(input.value)
