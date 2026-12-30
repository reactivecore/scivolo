//> using options -experimental
import scala.language.experimental.saferExceptions

class Forwarders extends Plain
class SuperCalls extends Stacked
class Overriding extends Concrete:
  override def a: Int ?=> Int = super.a + 1000
  override def b(x: Int): Int ?=> Int = super.b(x) + 1

trait More extends Stacked:
  override def b(x: Int): Int ?=> Int = super.b(x) + 5
  override def alias: Ctx[Int] = super.alias + 1
class Last extends Concrete, More

class Implementing extends Declared[Int ?=> Int]:
  def d: Int ?=> Int = summon[Int] + 7
  def g(x: Int): Int ?=> Int = x - summon[Int]

class In extends Inlined

class CheckedOver extends CheckedMore:
  override def c(x: Int): Int throws Failed = super.c(x) + 1

object Exported:
  val last = new Last
  export last.{b, alias as renamed}

def all(p: Plain)(using Int, String, Long): Unit =
  p.unit
  println((p.a, p.b(1), p.nested(1), p.alias, p.value, p.late))

object Use:
  def main(args: Array[String]): Unit =
    given Int = 3
    given String = "ab"
    given Long = 9L
    all(new Forwarders)
    all(new SuperCalls)
    all(new Overriding)
    all(new Last)

    val declared: Declared[Int ?=> Int] = new Implementing
    val sam: Sam = x => x * 2
    println((declared.d, declared.g(1), sam.running(5), new In().twice(1), Exported.b(1), Exported.renamed))

    try println((Throwing.f(4), Throwing.two(5), new CheckedMore {}.c(4), (new CheckedOver: Checked).c(4)))
    catch case _: (Failed | Late) => println("not thrown")
    try println(Throwing.f(-1))
    catch case _: Failed => println("failed")
    try println(Throwing.two(0))
    catch case _: (Failed | Late) => println("late")

    val accessors = classOf[SuperCalls].getMethods.filter(_.getName.contains("$super$"))
    val shown = accessors.map(m => s"${m.getName}(${m.getParameterTypes.mkString(",")}): ${m.getReturnType.getName}")
    shown.sorted.foreach(println)
